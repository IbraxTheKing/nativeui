//! `stderr` (paniques, signalements de NativeUI) vers le journal du système :
//! Android jette sinon ces lignes.

use std::ffi::{c_char, c_int, CString};
use std::io::{BufRead, BufReader};
use std::os::fd::FromRawFd;
use std::sync::Once;

#[link(name = "log")]
extern "C" {
    fn __android_log_write(priority: c_int, tag: *const c_char, text: *const c_char) -> c_int;
}

const WARN: c_int = 5;

pub(crate) fn redirect() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let mut fds = [0; 2];
        // SAFETY : `pipe` remplit les deux descripteurs, dont le premier
        // n'appartient ensuite qu'au `File`.
        let read = unsafe {
            if libc::pipe(fds.as_mut_ptr()) != 0 || libc::dup2(fds[1], libc::STDERR_FILENO) < 0 {
                return;
            }
            std::fs::File::from_raw_fd(fds[0])
        };
        std::thread::spawn(move || {
            for line in BufReader::new(read).lines().map_while(Result::ok) {
                if let Ok(text) = CString::new(line) {
                    // SAFETY : deux chaînes C valides pendant l'appel.
                    unsafe { __android_log_write(WARN, c"NativeUI".as_ptr(), text.as_ptr()) };
                }
            }
        });
    });
}
