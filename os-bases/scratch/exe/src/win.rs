//! What every part uses: how a function of Windows is written down, texts, and the last error.

/// Functions as Windows programs call them, and `find` to look one up by name.
macro_rules! win {
    ($( fn $n:ident($($a:ident: $t:ty),* $(,)?) $(-> $r:ty)? $b:block )*) => {
        $( #[allow(non_snake_case, unused_variables)] pub unsafe extern "win64" fn $n($($a: $t),*) $(-> $r)? $b )*
        #[allow(clippy::match_single_binding)]
        pub fn find(name: &str) -> Option<usize> { match name { $( stringify!($n) => Some($n as *const () as usize), )* _ => None } }
        /// The same with what it takes and gives, as written above: 32 bit programs are connected by that (old/mod.rs).
        #[allow(clippy::match_single_binding, dead_code)]
        pub fn sig(name: &str) -> Option<$crate::win::Sig> { match name { $( stringify!($n) => {
            const TAKES: &[(&str, usize)] = &[$( (stringify!($t), size_of::<$t>()) ),*];
            const GIVES: &[(&str, usize)] = &[$( (stringify!($r), size_of::<$r>()) )?];
            Some($crate::win::Sig { at: $n as *const () as usize, takes: TAKES, gives: GIVES })
        } )* _ => None } }
    };
}

/// How a function of ours is called: where it is, and each type's name and size.
#[derive(Clone, Copy)]
pub struct Sig { pub at: usize, pub takes: &'static [(&'static str, usize)], pub gives: &'static [(&'static str, usize)] }

pub type Handle = usize;
/// A function of the program's that we'll call. Write this (not usize) for every one: in a 32 bit program it's made callable on its way in.
pub type Back = usize;
pub const BAD: Handle = usize::MAX;

/// (their numbers are Microsoft's: facts.rs)
pub mod err {
    use crate::facts;
    pub const NOT_FOUND: u32 = facts::ERROR_FILE_NOT_FOUND;
    pub const PATH: u32 = facts::ERROR_PATH_NOT_FOUND;
    pub const DENIED: u32 = facts::ERROR_ACCESS_DENIED;
    pub const HANDLE: u32 = facts::ERROR_INVALID_HANDLE;
    pub const MEMORY: u32 = facts::ERROR_NOT_ENOUGH_MEMORY;
    pub const NO_MORE: u32 = facts::ERROR_NO_MORE_FILES;
    pub const SHARING: u32 = facts::ERROR_SHARING_VIOLATION;
    pub const EXISTS: u32 = facts::ERROR_FILE_EXISTS;
    pub const PARAMETER: u32 = facts::ERROR_INVALID_PARAMETER;
    pub const PIPE: u32 = facts::ERROR_BROKEN_PIPE;
    pub const FULL: u32 = facts::ERROR_DISK_FULL;
    pub const ROOM: u32 = facts::ERROR_INSUFFICIENT_BUFFER;
    pub const NO_MODULE: u32 = facts::ERROR_MOD_NOT_FOUND;
    pub const NO_PROC: u32 = facts::ERROR_PROC_NOT_FOUND;
    pub const NOT_EMPTY: u32 = facts::ERROR_DIR_NOT_EMPTY;
    pub const ALREADY: u32 = facts::ERROR_ALREADY_EXISTS;
    pub const NO_ENV: u32 = facts::ERROR_ENVVAR_NOT_FOUND;
    pub const DIRECTORY: u32 = facts::ERROR_DIRECTORY;
    pub const TIMEOUT: u32 = facts::ERROR_TIMEOUT;
}

pub fn set_error(e: u32) { crate::run::teb_u32(0x68, Some(e)); }
pub fn last_error() -> u32 { crate::run::teb_u32(0x68, None) }

/// What Linux said, as the number Windows has for it.
pub fn from_io(e: &std::io::Error) -> u32 {
    match e.raw_os_error().unwrap_or(0) {
        libc::ENOENT => err::NOT_FOUND,
        libc::ENOTDIR => err::PATH,
        libc::EACCES | libc::EPERM | libc::EROFS | libc::EISDIR => err::DENIED,
        libc::EEXIST => err::EXISTS,
        libc::ENOTEMPTY => err::NOT_EMPTY,
        libc::ENOSPC | libc::EDQUOT => err::FULL,
        libc::EPIPE => err::PIPE,
        libc::EBADF => err::HANDLE,
        libc::ENOMEM => err::MEMORY,
        libc::ETXTBSY | libc::EBUSY => err::SHARING,
        _ => err::PARAMETER,
    }
}

/// True to 1, and what went wrong kept for GetLastError.
pub fn ok(r: std::io::Result<()>) -> i32 { match r { Ok(()) => 1, Err(e) => { set_error(from_io(&e)); 0 } } }

pub unsafe fn wide(p: *const u16) -> String {
    if p.is_null() { return String::new() }
    let mut n = 0;
    while *p.add(n) != 0 { n += 1; }
    String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
}

pub unsafe fn narrow(p: *const u8) -> String {
    if p.is_null() { return String::new() }
    String::from_utf8_lossy(std::ffi::CStr::from_ptr(p as _).to_bytes()).into_owned()
}

/// A text into the program's own room, ended with 0. Gives its length, or the room it needs when that's too small (as most functions do).
pub unsafe fn put<T: Copy + Default>(text: &[T], to: *mut T, room: usize) -> u32 {
    if text.len() + 1 > room || to.is_null() { return text.len() as u32 + 1 }
    std::ptr::copy_nonoverlapping(text.as_ptr(), to, text.len());
    *to.add(text.len()) = T::default();
    text.len() as u32
}

pub fn w(s: &str) -> Vec<u16> { s.encode_utf16().collect() }

/// Kept for as long as the program runs, ended with 0.
pub fn keep_w(s: &str) -> *mut u16 { let mut v = w(s); v.push(0); Box::leak(v.into_boxed_slice()).as_mut_ptr() }
pub fn keep_a(s: &str) -> *mut u8 { let mut v = s.as_bytes().to_vec(); v.push(0); Box::leak(v.into_boxed_slice()).as_mut_ptr() }
