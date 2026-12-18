//! Minimal read-only SQLite access using the SQLite library that ships with
//! Windows (`winsqlite3.dll`). Núcleo uses it to import history and cookies
//! from Chrome, Edge, Brave and Firefox without adding a bundled database.

use std::ffi::{c_char, c_int, c_uchar, c_void};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::core::{HSTRING, PCSTR};

const SQLITE_OK: c_int = 0;
const SQLITE_ROW: c_int = 100;
const SQLITE_DONE: c_int = 101;
const SQLITE_NULL: c_int = 5;
const SQLITE_OPEN_READWRITE: c_int = 0x0000_0002;
#[cfg(test)]
const SQLITE_OPEN_CREATE: c_int = 0x0000_0004;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Text(String),
    Int(i64),
    Real(f64),
    Blob(Vec<u8>),
}

impl Value {
    pub fn as_str(&self) -> Option<String> {
        match self {
            Value::Null => None,
            Value::Text(text) => Some(text.clone()),
            Value::Int(number) => Some(number.to_string()),
            Value::Real(number) => Some(number.to_string()),
            Value::Blob(bytes) => Some(String::from_utf8_lossy(bytes).into_owned()),
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Value::Int(number) => Some(*number),
            Value::Real(number) => Some(*number as i64),
            Value::Text(text) => text.trim().parse().ok(),
            _ => None,
        }
    }

    pub fn as_bytes(&self) -> Vec<u8> {
        match self {
            Value::Blob(bytes) => bytes.clone(),
            Value::Text(text) => text.as_bytes().to_vec(),
            _ => Vec::new(),
        }
    }
}

#[derive(Clone, Copy)]
struct Api {
    open_v2: unsafe extern "system" fn(*const c_char, *mut *mut c_void, c_int, *const c_char) -> c_int,
    close_v2: unsafe extern "system" fn(*mut c_void) -> c_int,
    prepare_v2: unsafe extern "system" fn(*mut c_void, *const c_char, c_int, *mut *mut c_void, *mut *const c_char) -> c_int,
    step: unsafe extern "system" fn(*mut c_void) -> c_int,
    finalize: unsafe extern "system" fn(*mut c_void) -> c_int,
    column_count: unsafe extern "system" fn(*mut c_void) -> c_int,
    column_type: unsafe extern "system" fn(*mut c_void, c_int) -> c_int,
    column_text: unsafe extern "system" fn(*mut c_void, c_int) -> *const c_uchar,
    column_bytes: unsafe extern "system" fn(*mut c_void, c_int) -> c_int,
    column_int64: unsafe extern "system" fn(*mut c_void, c_int) -> i64,
    column_double: unsafe extern "system" fn(*mut c_void, c_int) -> f64,
    errmsg: unsafe extern "system" fn(*mut c_void) -> *const c_char,
    #[allow(dead_code)]
    exec: unsafe extern "system" fn(*mut c_void, *const c_char, *mut c_void, *mut c_void, *mut *mut c_char) -> c_int,
}

fn api() -> Result<Api, String> {
    static API: OnceLock<Result<Api, String>> = OnceLock::new();
    API.get_or_init(load_api).clone()
}

fn load_api() -> Result<Api, String> {
    unsafe {
        let module = LoadLibraryW(&HSTRING::from("winsqlite3.dll"))
            .map_err(|error| format!("winsqlite3.dll: {error}"))?;
        let symbol = |name: &'static [u8]| -> Result<*const (), String> {
            let address = GetProcAddress(module, PCSTR::from_raw(name.as_ptr()));
            address
                .map(|function| function as *const ())
                .ok_or_else(|| format!("winsqlite3.dll is missing {}", String::from_utf8_lossy(&name[..name.len() - 1])))
        };
        macro_rules! load {
            ($name:literal, $type:ty) => {{
                let pointer = symbol(concat!($name, "\0").as_bytes())?;
                std::mem::transmute::<*const (), $type>(pointer)
            }};
        }
        Ok(Api {
            open_v2: load!("sqlite3_open_v2", _),
            close_v2: load!("sqlite3_close_v2", _),
            prepare_v2: load!("sqlite3_prepare_v2", _),
            step: load!("sqlite3_step", _),
            finalize: load!("sqlite3_finalize", _),
            column_count: load!("sqlite3_column_count", _),
            column_type: load!("sqlite3_column_type", _),
            column_text: load!("sqlite3_column_text", _),
            column_bytes: load!("sqlite3_column_bytes", _),
            column_int64: load!("sqlite3_column_int64", _),
            column_double: load!("sqlite3_column_double", _),
            errmsg: load!("sqlite3_errmsg", _),
            exec: load!("sqlite3_exec", _),
        })
    }
}

pub struct Db {
    handle: *mut c_void,
    api: Api,
    /// Temporary folder that holds the copied database; removed on drop.
    temp_dir: Option<PathBuf>,
}

impl Drop for Db {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe { (self.api.close_v2)(self.handle) };
        }
        if let Some(dir) = &self.temp_dir {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

impl Db {
    /// Open a copy of a database that another program may be locking (browsers
    /// keep their databases open). The main file and its WAL/SHM/journal
    /// companions are copied into a private temporary folder. The copy is
    /// opened read-write so SQLite can recover a WAL that was not checkpointed
    /// when the other browser was still running.
    pub fn open_copy(path: &Path) -> Result<Self, String> {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let unique = format!(
            "nucleo-sync-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        );
        let dir = std::env::temp_dir().join(unique);
        std::fs::create_dir_all(&dir).map_err(|error| format!("temp folder: {error}"))?;
        let target = dir.join("db.sqlite");
        let mut copied = None;
        for attempt in 0..4 {
            match std::fs::copy(path, &target) {
                Ok(_) => {
                    copied = Some(Ok(()));
                    break;
                }
                Err(error) => {
                    copied = Some(Err(error));
                    if attempt < 3 {
                        std::thread::sleep(std::time::Duration::from_millis(120));
                    }
                }
            }
        }
        if let Some(Err(error)) = copied {
            let _ = std::fs::remove_dir_all(&dir);
            return Err(format!("copy database: {error}"));
        }
        for suffix in ["-wal", "-shm", "-journal"] {
            let mut source = path.as_os_str().to_os_string();
            source.push(suffix);
            let source = PathBuf::from(source);
            if source.exists() {
                let mut name = std::ffi::OsString::from("db.sqlite");
                name.push(suffix);
                let _ = std::fs::copy(&source, dir.join(name));
            }
        }
        let mut db = Db::open_read_write(&target)?;
        db.temp_dir = Some(dir);
        Ok(db)
    }

    fn open_read_write(path: &Path) -> Result<Self, String> {
        let api = api()?;
        let mut handle: *mut c_void = std::ptr::null_mut();
        let bytes = path.to_string_lossy().into_owned();
        let c_path = std::ffi::CString::new(bytes.as_bytes())
            .map_err(|_| "invalid database path".to_string())?;
        let code = unsafe {
            (api.open_v2)(
                c_path.as_ptr(),
                &mut handle,
                SQLITE_OPEN_READWRITE,
                std::ptr::null(),
            )
        };
        if code != SQLITE_OK {
            let message = if handle.is_null() {
                format!("sqlite error {code}")
            } else {
                let text = unsafe { c_string((api.errmsg)(handle)) };
                unsafe { (api.close_v2)(handle) };
                text
            };
            return Err(message);
        }
        Ok(Self { handle, api, temp_dir: None })
    }

    pub fn query(&self, sql: &str) -> Result<Vec<Vec<Value>>, String> {
        let c_sql = std::ffi::CString::new(sql.as_bytes()).map_err(|_| "invalid SQL".to_string())?;
        let mut statement: *mut c_void = std::ptr::null_mut();
        let code = unsafe {
            (self.api.prepare_v2)(self.handle, c_sql.as_ptr(), -1, &mut statement, std::ptr::null_mut())
        };
        if code != SQLITE_OK || statement.is_null() {
            return Err(unsafe { c_string((self.api.errmsg)(self.handle)) });
        }
        let mut rows = Vec::new();
        loop {
            let step = unsafe { (self.api.step)(statement) };
            if step == SQLITE_ROW {
                let count = unsafe { (self.api.column_count)(statement) };
                let mut row = Vec::with_capacity(count.max(0) as usize);
                for index in 0..count {
                    let kind = unsafe { (self.api.column_type)(statement, index) };
                    let value = match kind {
                        SQLITE_NULL => Value::Null,
                        1 => Value::Int(unsafe { (self.api.column_int64)(statement, index) }),
                        2 => Value::Real(unsafe { (self.api.column_double)(statement, index) }),
                        3 => {
                            let pointer = unsafe { (self.api.column_text)(statement, index) };
                            let length = unsafe { (self.api.column_bytes)(statement, index) }.max(0) as usize;
                            if pointer.is_null() {
                                Value::Text(String::new())
                            } else {
                                let bytes = unsafe { std::slice::from_raw_parts(pointer, length) };
                                Value::Text(String::from_utf8_lossy(bytes).into_owned())
                            }
                        }
                        _ => {
                            let pointer = unsafe { (self.api.column_text)(statement, index) };
                            let length = unsafe { (self.api.column_bytes)(statement, index) }.max(0) as usize;
                            if pointer.is_null() {
                                Value::Blob(Vec::new())
                            } else {
                                let bytes = unsafe { std::slice::from_raw_parts(pointer, length) };
                                Value::Blob(bytes.to_vec())
                            }
                        }
                    };
                    row.push(value);
                }
                rows.push(row);
            } else if step == SQLITE_DONE {
                break;
            } else {
                let message = unsafe { c_string((self.api.errmsg)(self.handle)) };
                unsafe { (self.api.finalize)(statement) };
                return Err(message);
            }
        }
        unsafe { (self.api.finalize)(statement) };
        Ok(rows)
    }
}

unsafe fn c_string(pointer: *const c_char) -> String {
    if pointer.is_null() {
        return String::new();
    }
    unsafe { std::ffi::CStr::from_ptr(pointer) }
        .to_string_lossy()
        .into_owned()
}

/// Create or modify a database. Only used by tests to build synthetic browser
/// profiles.
#[cfg(test)]
pub fn execute(path: &Path, sql: &str) -> Result<(), String> {
    let api = api()?;
    let mut handle: *mut c_void = std::ptr::null_mut();
    let c_path = std::ffi::CString::new(path.to_string_lossy().as_bytes())
        .map_err(|_| "invalid database path".to_string())?;
    let code = unsafe {
        (api.open_v2)(
            c_path.as_ptr(),
            &mut handle,
            SQLITE_OPEN_READWRITE | SQLITE_OPEN_CREATE,
            std::ptr::null(),
        )
    };
    if code != SQLITE_OK {
        return Err(format!("sqlite open error {code}"));
    }
    let c_sql = std::ffi::CString::new(sql.as_bytes()).map_err(|_| "invalid SQL".to_string())?;
    let code = unsafe { (api.exec)(handle, c_sql.as_ptr(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) };
    let message = if code == SQLITE_OK {
        Ok(())
    } else {
        Err(unsafe { c_string((api.errmsg)(handle)) })
    };
    unsafe { (api.close_v2)(handle) };
    message
}
