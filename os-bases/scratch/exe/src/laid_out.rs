//! A test only: the structs the parts for text programs, files and the network read and write by hand, held against Microsoft's (facts.rs), for 64 and for 32 bit.
//! The numbers here are the ones in our code: change both together.
use crate::facts::STRUCTS;

fn both(n: usize) -> (usize, usize) { (n, n) }

#[test]
fn what_we_write_by_hand_is_where_microsoft_has_it() {
    for (s, parts) in [
        ("PROCESSENTRY32W", &[("th32ProcessID", both(8)), ("cntThreads", (28, 20)), ("th32ParentProcessID", (32, 24)), ("pcPriClassBase", (36, 28)), ("szExeFile", (44, 36))][..]),
        ("PROCESSENTRY32", &[("th32ProcessID", both(8)), ("cntThreads", (28, 20)), ("th32ParentProcessID", (32, 24)), ("szExeFile", (44, 36))]),
        ("OVERLAPPED", &[("Internal", both(0)), ("InternalHigh", (8, 4)), ("Anonymous", (16, 8)), ("hEvent", (24, 16))]),
        ("OVERLAPPED_ENTRY", &[("lpCompletionKey", both(0)), ("lpOverlapped", (8, 4)), ("Internal", (16, 8)), ("dwNumberOfBytesTransferred", (24, 12)), ("", (32, 16))]),
        ("SECURITY_ATTRIBUTES", &[("bInheritHandle", (16, 8))]),
        ("TOKEN_GROUPS", &[("Groups", (8, 4))]),
        ("TOKEN_PRIVILEGES", &[("Privileges", both(4))]),
        ("SID_AND_ATTRIBUTES", &[("Attributes", (8, 4)), ("", (16, 8))]),
        ("LUID_AND_ATTRIBUTES", &[("Attributes", both(8)), ("", both(12))]),
        ("ACL", &[("AclSize", both(2)), ("AceCount", both(4)), ("", both(8))]),
        ("ACCESS_ALLOWED_ACE", &[("Mask", both(4)), ("SidStart", both(8))]),
        ("SID", &[("SubAuthorityCount", both(1)), ("IdentifierAuthority", both(2)), ("SubAuthority", both(8))]),
        ("WSADATA", &[("wHighVersion", both(2)), ("szDescription", (16, 4)), ("szSystemStatus", (16 + 257, 4 + 257)), ("", (408, 400))]),
        ("ADDRINFOA", &[("ai_family", both(4)), ("ai_socktype", both(8)), ("ai_protocol", both(12)), ("ai_addrlen", both(16)), ("ai_canonname", (24, 20)), ("ai_addr", (32, 24)), ("ai_next", (40, 28)), ("", (48, 32))]),
        ("ADDRINFOW", &[("ai_addrlen", both(16)), ("ai_canonname", (24, 20)), ("ai_addr", (32, 24)), ("ai_next", (40, 28)), ("", (48, 32))]),
        ("HOSTENT", &[("h_aliases", (8, 4)), ("h_addrtype", (16, 8)), ("h_length", (18, 10)), ("h_addr_list", (24, 12)), ("", (32, 16))]),
        ("FD_SET", &[("fd_array", (8, 4)), ("", (520, 260))]),
        ("WSABUF", &[("buf", (8, 4)), ("", (16, 8))]),
        ("WSAPOLLFD", &[("events", (8, 4)), ("revents", (10, 6)), ("", (16, 8))]),
        ("LINGER", &[("l_linger", both(2)), ("", both(4))]),
        ("WSANETWORKEVENTS", &[("iErrorCode", both(4)), ("", both(44))]),
        ("SOCKADDR_IN", &[("sin_port", both(2)), ("sin_addr", both(4)), ("", both(16))]),
        ("SOCKADDR_IN6", &[("sin6_port", both(2)), ("sin6_addr", both(8)), ("", both(28))]),
        ("TIME_ZONE_INFORMATION", &[("StandardName", both(4)), ("StandardDate", both(68)), ("StandardBias", both(84)), ("DaylightName", both(88)), ("DaylightDate", both(152)), ("DaylightBias", both(168)), ("", both(172))]),
        ("DYNAMIC_TIME_ZONE_INFORMATION", &[("TimeZoneKeyName", both(172)), ("", both(432))]),
        ("INPUT_RECORD", &[("Event", both(4)), ("", both(20))]),
        ("KEY_EVENT_RECORD", &[("wRepeatCount", both(4)), ("wVirtualKeyCode", both(6)), ("wVirtualScanCode", both(8)), ("uChar", both(10)), ("dwControlKeyState", both(12))]),
        ("CONSOLE_SCREEN_BUFFER_INFO", &[("dwCursorPosition", both(4)), ("wAttributes", both(8)), ("srWindow", both(10)), ("dwMaximumWindowSize", both(18)), ("", both(22))]),
        ("CONSOLE_CURSOR_INFO", &[("bVisible", both(4)), ("", both(8))]),
        ("CHAR_INFO", &[("Attributes", both(2)), ("", both(4))]),
        ("FILE_BASIC_INFO", &[("LastAccessTime", both(8)), ("LastWriteTime", both(16)), ("ChangeTime", both(24)), ("FileAttributes", both(32)), ("", both(40))]),
        ("FILE_STANDARD_INFO", &[("EndOfFile", both(8)), ("NumberOfLinks", both(16)), ("DeletePending", both(20)), ("Directory", both(21)), ("", both(24))]),
        ("FILE_NAME_INFO", &[("FileName", both(4))]),
        ("FILE_ATTRIBUTE_TAG_INFO", &[("ReparseTag", both(4)), ("", both(8))]),
        ("FILE_ID_INFO", &[("FileId", both(8)), ("", both(24))]),
        ("FILE_RENAME_INFO", &[("FileNameLength", (16, 8)), ("FileName", (20, 12))]),
        ("FILE_NOTIFY_INFORMATION", &[("Action", both(4)), ("FileNameLength", both(8)), ("FileName", both(12))]),
        ("WIN32_FIND_STREAM_DATA", &[("cStreamName", both(8)), ("", both(600))]),
        ("WIN32_FIND_DATAW", &[("ftCreationTime", both(4)), ("nFileSizeHigh", both(28)), ("nFileSizeLow", both(32)), ("dwReserved0", both(36)), ("cFileName", both(44)), ("", both(592))]),
        ("WIN32_FIND_DATAA", &[("cFileName", both(44)), ("", both(320))]),
        ("PEB", &[("ProcessParameters", (32, 16))]),
        ("RTL_USER_PROCESS_PARAMETERS", &[("ImagePathName", (96, 56)), ("CommandLine", (112, 64))]),
        ("UNICODE_STRING", &[("MaximumLength", both(2)), ("Buffer", (8, 4)), ("", (16, 8))]),
        ("STARTUPINFOW", &[("dwFlags", (60, 44)), ("wShowWindow", (64, 48)), ("hStdInput", (80, 56)), ("hStdOutput", (88, 60)), ("hStdError", (96, 64)), ("", (104, 68))]),
        ("PROCESS_INFORMATION", &[("hThread", (8, 4)), ("dwProcessId", (16, 8)), ("dwThreadId", (20, 12)), ("", (24, 16))]),
    ] {
        let f = STRUCTS.iter().find(|f| f.0 == s).unwrap_or_else(|| panic!("{s} isn't in facts.rs"));
        for (p, want) in parts {
            // (no name: how long the whole of it is)
            let is = if p.is_empty() { (f.1, f.2) } else { let x = f.3.iter().find(|x| x.0 == *p).unwrap_or_else(|| panic!("{s} has no {p}")); (x.1, x.2) };
            assert_eq!((is.0 as usize, is.1 as usize), *want, "{s}.{p}");
        }
    }
}
