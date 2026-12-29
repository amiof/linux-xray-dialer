pub mod dns;
use std::{
    fs, io,
    mem::size_of,
    os::windows::io::{FromRawHandle, OwnedHandle},
    path::Path,
    ptr,
};
use tokio::{
    net::windows::named_pipe::{ClientOptions, NamedPipeClient, NamedPipeServer, ServerOptions},
    process::Child,
};
use windows_sys::Win32::{
    NetworkManagement::IpHelper::*, Networking::WinSock::AF_INET, System::JobObjects::*,
};

pub fn supervise(child: &Child) -> io::Result<OwnedHandle> {
    // The supervisor owns the only job handle. Closing it terminates Xray even on a crash.
    unsafe {
        let raw = CreateJobObjectW(ptr::null(), ptr::null());
        if raw.is_null() {
            return Err(io::Error::last_os_error());
        }
        let job = OwnedHandle::from_raw_handle(raw);
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if SetInformationJobObject(
            raw,
            JobObjectExtendedLimitInformation,
            ptr::from_ref(&limits).cast(),
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        ) == 0
            || AssignProcessToJobObject(
                raw,
                child
                    .raw_handle()
                    .ok_or_else(|| io::Error::other("Xray exited"))?,
            ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(job)
    }
}

pub fn owns(pid: u32, port: u16) -> io::Result<bool> {
    let mut data = vec![0u32; 1024];
    loop {
        let mut bytes = (data.len() * 4) as u32;
        // The IPv4 owner table is a DWORD count followed by that many aligned rows.
        let code = unsafe {
            GetExtendedTcpTable(
                data.as_mut_ptr().cast(),
                &mut bytes,
                0,
                AF_INET as u32,
                TCP_TABLE_OWNER_PID_LISTENER,
                0,
            )
        };
        if code == windows_sys::Win32::Foundation::ERROR_NO_DATA {
            return Ok(false);
        }
        if code == windows_sys::Win32::Foundation::ERROR_INSUFFICIENT_BUFFER {
            data.resize((bytes as usize).div_ceil(4), 0);
            continue;
        }
        if code != 0 {
            return Err(io::Error::from_raw_os_error(code as i32));
        }
        let count = data[0] as usize;
        if count > (data.len() - 1) * 4 / size_of::<MIB_TCPROW_OWNER_PID>() {
            return Err(io::Error::other("invalid TCP table"));
        }
        let rows = unsafe {
            std::slice::from_raw_parts(data[1..].as_ptr().cast::<MIB_TCPROW_OWNER_PID>(), count)
        };
        return Ok(rows.iter().any(|r| {
            r.dwOwningPid == pid
                && r.dwLocalAddr == u32::from_ne_bytes([127, 0, 0, 1])
                && u16::from_be(r.dwLocalPort as u16) == port
        }));
    }
}

pub struct Listener {
    name: String,
    pipe: NamedPipeServer,
}
fn name(id: uuid::Uuid) -> String {
    format!(r"\\.\pipe\native-dialer-{id}")
}
impl Listener {
    pub fn bind(path: &Path) -> io::Result<Self> {
        let id = uuid::Uuid::new_v4();
        let name = name(id);
        let pipe = ServerOptions::new()
            .first_pipe_instance(true)
            .reject_remote_clients(true)
            .create(&name)?;
        fs::write(path, id.to_string())?;
        Ok(Self { name, pipe })
    }
    pub async fn accept(&mut self) -> io::Result<(NamedPipeServer, ())> {
        self.pipe.connect().await?;
        let next = ServerOptions::new()
            .reject_remote_clients(true)
            .create(&self.name)?;
        Ok((std::mem::replace(&mut self.pipe, next), ()))
    }
}
pub fn connect(dir: &Path) -> io::Result<NamedPipeClient> {
    let id = fs::read_to_string(dir.join("control"))?
        .parse()
        .map_err(|_| io::Error::other("invalid control ID"))?;
    ClientOptions::new().open(name(id))
}
