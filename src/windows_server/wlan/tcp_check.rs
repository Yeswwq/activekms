use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use crate::console::{AppEvent, LogHelper};

use super::WlanError;

const DEFAULT_TIMEOUT_MS: u64 = 2000;

pub struct TcpChecker {
    timeout: Duration,
}

impl TcpChecker {
    pub fn new(timeout_ms: Option<u64>) -> Self {
        Self {
            timeout: Duration::from_millis(timeout_ms.unwrap_or(DEFAULT_TIMEOUT_MS)),
        }
    }

    pub fn check_port(&self, addr: IpAddr, port: u16) -> Result<Duration, WlanError> {
        let socket_addr = SocketAddr::new(addr, port);
        let start = Instant::now();
        
        match TcpStream::connect_timeout(&socket_addr, self.timeout) {
            Ok(_) => Ok(start.elapsed()),
            Err(e) => Err(WlanError::new(0, format!("TCP连接失败: {}:{} - {}", addr, port, e))),
        }
    }

    pub fn check_ipv4_port(&self, addr: Ipv4Addr, port: u16) -> Result<Duration, WlanError> {
        self.check_port(IpAddr::V4(addr), port)
    }

    pub fn check_multiple_ports(&self, addr: Ipv4Addr, ports: &[u16]) -> Result<(Duration, u16), WlanError> {
        for &port in ports {
            if let Ok(duration) = self.check_ipv4_port(addr, port) {
                return Ok((duration, port));
            }
        }
        Err(WlanError::new(0, format!("所有端口测试失败: {:?}", ports)))
    }

    pub fn check_host_port(&self, host: &str, port: u16) -> Result<Duration, WlanError> {
        let addr_str = format!("{}:{}", host, port);
        let start = Instant::now();
        
        match addr_str.to_socket_addrs() {
            Ok(addrs) => {
                for addr in addrs {
                    match TcpStream::connect_timeout(&addr, self.timeout) {
                        Ok(_) => return Ok(start.elapsed()),
                        Err(_) => continue,
                    }
                }
                Err(WlanError::new(0, format!("主机所有地址连接失败: {}:{}", host, port)))
            }
            Err(e) => Err(WlanError::new(0, format!("解析主机地址失败: {} - {}", host, e))),
        }
    }

    pub fn check_host_multiple_ports(&self, host: &str, ports: &[u16]) -> Result<(Duration, u16), WlanError> {
        for port in ports {
            if let Ok(duration) = self.check_host_port(host, *port) {
                return Ok((duration, *port));
            }
        }
        Err(WlanError::new(0, format!("主机所有端口测试失败: {} {:?}", host, ports)))
    }
}

pub struct ConnectivityResult {
    pub ip_duration: Duration,
    pub ip_address: String,
    pub ip_port: u16,
    pub domain_duration: Duration,
    pub domain_name: String,
    pub domain_port: u16,
}

pub fn check_network_connectivity_fast(timeout_ms: u64) -> Result<(Duration, String, Option<String>), WlanError> {
    let result = check_network_connectivity_full(timeout_ms)?;
    Ok((result.ip_duration, result.ip_address, Some(result.domain_name)))
}

pub fn check_network_connectivity_full(timeout_ms: u64) -> Result<ConnectivityResult, WlanError> {
    let checker = TcpChecker::new(Some(timeout_ms));
    
    let dns_ips = [
        Ipv4Addr::new(223, 5, 5, 5),
        Ipv4Addr::new(114, 114, 114, 114),
        Ipv4Addr::new(119, 29, 29, 29),
    ];
    
    let ip_ports = [53, 80];
    
    let mut ip_success: Option<(Duration, Ipv4Addr, u16)> = None;
    for ip in &dns_ips {
        if let Ok((duration, port)) = checker.check_multiple_ports(*ip, &ip_ports) {
            ip_success = Some((duration, *ip, port));
            break;
        }
    }
    
    let domains = [
        "www.baidu.com",
        "www.qq.com",
        "www.cctv.com",
    ];
    
    let domain_ports = [80, 443];
    
    let mut domain_success: Option<(Duration, String, u16)> = None;
    for domain in &domains {
        if let Ok((duration, port)) = checker.check_host_multiple_ports(domain, &domain_ports) {
            domain_success = Some((duration, domain.to_string(), port));
            break;
        }
    }
    
    match (ip_success, domain_success) {
        (Some((ip_dur, ip, ip_port)), Some((dom_dur, domain, dom_port))) => {
            Ok(ConnectivityResult {
                ip_duration: ip_dur,
                ip_address: ip.to_string(),
                ip_port,
                domain_duration: dom_dur,
                domain_name: domain,
                domain_port: dom_port,
            })
        }
        (None, Some(_)) => {
            Err(WlanError::new(0, "IP地址测试失败，但域名测试成功，网络可能存在DNS问题"))
        }
        (Some(_), None) => {
            Err(WlanError::new(0, "IP地址测试成功，但域名测试失败，DNS解析可能存在问题"))
        }
        (None, None) => {
            Err(WlanError::new(0, "IP地址和域名测试均失败，网络不可用"))
        }
    }
}

pub fn check_network_connectivity_full_with_log(
    sender: &Sender<AppEvent>,
    timeout_ms: u64,
) -> Result<ConnectivityResult, WlanError> {
    let checker = TcpChecker::new(Some(timeout_ms));
    
    let dns_ips = [
        Ipv4Addr::new(223, 5, 5, 5),
        Ipv4Addr::new(114, 114, 114, 114),
        Ipv4Addr::new(119, 29, 29, 29),
    ];
    
    let ip_ports = [53, 80];
    
    LogHelper::info(sender, "开始IP地址连通性测试...");
    let mut ip_success: Option<(Duration, Ipv4Addr, u16)> = None;
    
    let total_ip_tests = dns_ips.len() * ip_ports.len();
    let mut current_ip_test = 0;
    
    for ip in &dns_ips {
        for &port in &ip_ports {
            current_ip_test += 1;
            LogHelper::info(sender, format!("IP地址测试中 ({}/{})...", current_ip_test, total_ip_tests));
            match checker.check_ipv4_port(*ip, port) {
                Ok(duration) => {
                    ip_success = Some((duration, *ip, port));
                    break;
                }
                Err(_) => continue,
            }
        }
        if ip_success.is_some() {
            break;
        }
    }
    
    let domains = [
        "www.baidu.com",
        "www.qq.com",
        "www.cctv.com",
    ];
    
    let domain_ports = [80, 443];
    
    LogHelper::info(sender, "开始域名连通性测试...");
    let mut domain_success: Option<(Duration, String, u16)> = None;
    
    let total_domain_tests = domains.len() * domain_ports.len();
    let mut current_domain_test = 0;
    
    for domain in &domains {
        for &port in &domain_ports {
            current_domain_test += 1;
            LogHelper::info(sender, format!("域名测试中 ({}/{})...", current_domain_test, total_domain_tests));
            match checker.check_host_port(domain, port) {
                Ok(duration) => {
                    domain_success = Some((duration, domain.to_string(), port));
                    break;
                }
                Err(_) => continue,
            }
        }
        if domain_success.is_some() {
            break;
        }
    }
    
    match (ip_success, domain_success) {
        (Some((ip_dur, ip, ip_port)), Some((dom_dur, domain, dom_port))) => {
            LogHelper::success(sender, format!(
                "IP地址测试成功: {}:{} ({:.0}ms)",
                ip, ip_port, ip_dur.as_millis()
            ));
            LogHelper::success(sender, format!(
                "域名测试成功: {}:{} ({:.0}ms)",
                domain, dom_port, dom_dur.as_millis()
            ));
            Ok(ConnectivityResult {
                ip_duration: ip_dur,
                ip_address: ip.to_string(),
                ip_port,
                domain_duration: dom_dur,
                domain_name: domain,
                domain_port: dom_port,
            })
        }
        (None, Some(_)) => {
            LogHelper::warning(sender, "IP地址连接测试失败");
            Err(WlanError::new(0, "IP地址测试失败，但域名测试成功，网络可能存在DNS问题"))
        }
        (Some(_), None) => {
            LogHelper::warning(sender, "域名连接测试失败");
            Err(WlanError::new(0, "IP地址测试成功，但域名测试失败，DNS解析可能存在问题"))
        }
        (None, None) => {
            LogHelper::warning(sender, "IP地址和域名连接测试失败");
            Err(WlanError::new(0, "IP地址和域名测试均失败，网络不可用"))
        }
    }
}

pub fn check_network_connectivity_with_retry(
    timeout_ms: u64,
    max_retries: usize,
    initial_delay_ms: u64,
) -> Result<(Duration, String, Option<String>), WlanError> {
    for attempt in 0..max_retries {
        if attempt > 0 {
            let delay = initial_delay_ms * (1 << attempt.min(3));
            std::thread::sleep(Duration::from_millis(delay));
        }
        
        match check_network_connectivity_fast(timeout_ms) {
            Ok((duration, address, domain)) => return Ok((duration, address, domain)),
            Err(_) => continue,
        }
    }
    
    Err(WlanError::new(0, "网络不可用"))
}

#[allow(dead_code)]
pub fn is_network_available(timeout_ms: u64) -> bool {
    check_network_connectivity_fast(timeout_ms).is_ok()
}

#[allow(dead_code)]
pub fn check_network_connectivity_with_retry_log(
    sender: &Sender<AppEvent>,
    timeout_ms: u64,
    max_retries: usize,
    initial_delay_ms: u64,
) -> Result<ConnectivityResult, WlanError> {
    for attempt in 0..max_retries {
        if attempt > 0 {
            let delay = initial_delay_ms * (1 << attempt.min(3));
            std::thread::sleep(Duration::from_millis(delay));
        }
        
        LogHelper::info(sender, format!("网络连通性检测中 ({}/{})...", attempt + 1, max_retries));
        match check_network_connectivity_full(timeout_ms) {
            Ok(result) => return Ok(result),
            Err(e) => {
                LogHelper::warning(sender, format!(
                    "第 {} 次网络连通性检测失败: {}",
                    attempt + 1,
                    e
                ));
            }
        }
    }
    
    Err(WlanError::new(0, format!("网络连通性检测失败，已重试 {} 次", max_retries)))
}
