use std::{io, mem::zeroed, ptr, time::Duration};
use windows_sys::Win32::{
    Foundation::HANDLE,
    NetworkManagement::{IpHelper::ConvertInterfaceAliasToLuid, WindowsFilteringPlatform::*},
};

pub struct Guard(HANDLE);
impl Drop for Guard {
    fn drop(&mut self) {
        unsafe {
            FwpmEngineClose0(self.0);
        }
    }
}

fn check(code: u32) -> io::Result<()> {
    if code == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(code as i32))
    }
}

pub async fn protect() -> io::Result<Guard> {
    // Wintun can appear after the SOCKS listener is ready.
    let mut luid = unsafe { zeroed() };
    for _ in 0..50 {
        if unsafe { ConvertInterfaceAliasToLuid(windows_sys::w!("ndtun0"), &mut luid) } == 0 {
            return install(unsafe { luid.Value });
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    Err(io::Error::new(
        io::ErrorKind::NotFound,
        "ndtun0 unavailable",
    ))
}

fn install(mut luid: u64) -> io::Result<Guard> {
    // Dynamic sessions release all filters on close, including supervisor crashes.
    unsafe {
        let mut session: FWPM_SESSION0 = zeroed();
        session.flags = FWPM_SESSION_FLAG_DYNAMIC;
        let mut engine = ptr::null_mut();
        check(FwpmEngineOpen0(
            ptr::null(),
            10,
            ptr::null(),
            &session,
            &mut engine,
        ))?;
        let guard = Guard(engine);
        check(FwpmTransactionBegin0(engine, 0))?;
        let mut name: Vec<_> = "Native Dialer DNS protection\0".encode_utf16().collect();
        let condition = |field, comparison, kind, value| FWPM_FILTER_CONDITION0 {
            fieldKey: field,
            matchType: comparison,
            conditionValue: FWP_CONDITION_VALUE0 {
                r#type: kind,
                Anonymous: value,
            },
        };
        for layer in [
            FWPM_LAYER_ALE_AUTH_CONNECT_V4,
            FWPM_LAYER_ALE_AUTH_CONNECT_V6,
        ] {
            for protocol in [6, 17] {
                for port in [53, 853] {
                    let mut conditions = [
                        condition(
                            FWPM_CONDITION_IP_LOCAL_INTERFACE,
                            FWP_MATCH_NOT_EQUAL,
                            FWP_UINT64,
                            FWP_CONDITION_VALUE0_0 { uint64: &mut luid },
                        ),
                        condition(
                            FWPM_CONDITION_FLAGS,
                            FWP_MATCH_FLAGS_NONE_SET,
                            FWP_UINT32,
                            FWP_CONDITION_VALUE0_0 {
                                uint32: FWP_CONDITION_FLAG_IS_LOOPBACK,
                            },
                        ),
                        condition(
                            FWPM_CONDITION_IP_PROTOCOL,
                            FWP_MATCH_EQUAL,
                            FWP_UINT8,
                            FWP_CONDITION_VALUE0_0 { uint8: protocol },
                        ),
                        condition(
                            FWPM_CONDITION_IP_REMOTE_PORT,
                            FWP_MATCH_EQUAL,
                            FWP_UINT16,
                            FWP_CONDITION_VALUE0_0 { uint16: port },
                        ),
                    ];
                    let mut filter: FWPM_FILTER0 = zeroed();
                    filter.displayData.name = name.as_mut_ptr();
                    filter.layerKey = layer;
                    filter.subLayerKey = FWPM_SUBLAYER_UNIVERSAL;
                    filter.action.r#type = FWP_ACTION_BLOCK;
                    filter.numFilterConditions = conditions.len() as u32;
                    filter.filterCondition = conditions.as_mut_ptr();
                    check(FwpmFilterAdd0(
                        engine,
                        &filter,
                        ptr::null_mut(),
                        ptr::null_mut(),
                    ))?;
                }
            }
        }
        check(FwpmTransactionCommit0(engine))?;
        Ok(guard)
    }
}

#[test]
#[ignore = "requires an elevated Windows session with IPv4 connectivity and no active VPN"]
fn temporary_dns_filters() {
    use std::net::{SocketAddr, TcpStream, UdpSocket};
    let external =
        std::env::var("ND_TEST_DNS").expect("Set ND_TEST_DNS to a reachable IPv4 DNS server");
    let query = || -> io::Result<usize> {
        let socket = UdpSocket::bind("0.0.0.0:0")?;
        socket.set_read_timeout(Some(Duration::from_secs(3)))?;
        socket.connect((external.as_str(), 53))?;
        socket.send(b"\x12\x34\x01\x00\x00\x01\x00\x00\x00\x00\x00\x00\x07example\x03com\x00\x00\x01\x00\x01")?;
        socket.recv(&mut [0; 512])
    };
    assert!(query().unwrap() >= 12);
    let guard = install(0).unwrap();
    let blocked = query();
    println!("UDP DNS during protection: {blocked:?}");
    let mut tcp = Vec::new();
    for port in [53, 853] {
        let local = UdpSocket::bind(("127.0.0.1", port)).unwrap();
        local
            .set_read_timeout(Some(Duration::from_secs(1)))
            .unwrap();
        local.send_to(&[1], local.local_addr().unwrap()).unwrap();
        local.recv(&mut [0]).unwrap();
        let addr: SocketAddr = format!("{external}:{port}").parse().unwrap();
        let result = TcpStream::connect_timeout(&addr, Duration::from_secs(2));
        println!("TCP {port}: {result:?}");
        tcp.push(result.err().and_then(|e| e.raw_os_error()));
    }
    drop(guard);
    assert!(query().unwrap() >= 12);
    assert!(matches!(
        blocked.unwrap_err().raw_os_error(),
        Some(10013 | 10060 | 10035)
    ));
    assert_eq!(tcp, [Some(10013), Some(10013)]);
}
