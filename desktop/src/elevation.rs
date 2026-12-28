use std::{path::Path, ptr};
#[link(name = "shell32")]
unsafe extern "system" {
    fn IsUserAnAdmin() -> i32;
    fn ShellExecuteW(
        hwnd: usize,
        op: *const u16,
        file: *const u16,
        params: *const u16,
        dir: *const u16,
        show: i32,
    ) -> isize;
}
pub fn admin() -> bool {
    unsafe { IsUserAnAdmin() != 0 }
}
pub fn relaunch(path: &Path, action: &str) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    let exe = std::env::current_exe().map_err(crate::err)?;
    let file: Vec<_> = exe.as_os_str().encode_wide().chain([0]).collect();
    let verb: Vec<_> = "runas".encode_utf16().chain([0]).collect();
    let path = path.to_str().ok_or("Invalid config path")?;
    if path.contains('"') || !matches!(action, "start" | "restart") {
        return Err("Invalid TUN launch".into());
    }
    let args: Vec<_> = format!("--resume-tun {action} \"{path}\"")
        .encode_utf16()
        .chain([0])
        .collect();
    // ShellExecute requests interactive UAC consent. Arguments never pass through a shell.
    let code = unsafe {
        ShellExecuteW(
            0,
            verb.as_ptr(),
            file.as_ptr(),
            args.as_ptr(),
            ptr::null(),
            1,
        )
    };
    if code <= 32 {
        return Err(format!(
            "Windows administrator approval cancelled or failed ({code})"
        ));
    }
    Ok(())
}
