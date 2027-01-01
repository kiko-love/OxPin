use std::ffi::c_void;
use std::ptr::NonNull;

unsafe extern "C" {
    fn ox_reader_open(bytes: *const u8, len: usize) -> *mut c_void;
    fn ox_reader_run(
        session: *mut c_void,
        src: *mut f32,
        w: usize,
        out: *mut f32,
        n: usize,
    ) -> bool;
    fn ox_reader_free(session: *mut c_void);
}

pub struct TableSession(NonNull<c_void>);
// SAFETY: The CPU session is not bound to the creating thread. Each call
// needs exclusive access and owns both tensors until synchronous Run returns.
unsafe impl Send for TableSession {}
impl TableSession {
    pub fn new(model: &[u8]) -> Option<Self> {
        // SAFETY: CreateSessionFromArray parses the model before returning.
        NonNull::new(unsafe { ox_reader_open(model.as_ptr(), model.len()) }).map(Self)
    }
    pub fn evaluate(&mut self, input: &mut [f32], width: usize, out: &mut [f32]) -> bool {
        if !(8..=1536).contains(&width) || input.len() != 144 * width || out.is_empty() {
            return false;
        }
        // SAFETY: exact NCHW input size checked above and output size verified by ORT before copy.
        unsafe {
            ox_reader_run(
                self.0.as_ptr(),
                input.as_mut_ptr(),
                width,
                out.as_mut_ptr(),
                out.len(),
            )
        }
    }
}
impl Drop for TableSession {
    fn drop(&mut self) {
        // SAFETY: This handle has one owner and all calls have returned.
        unsafe { ox_reader_free(self.0.as_ptr()) }
    }
}
