use super::*;
use hickory_resolver::{
    TokioResolver,
    config::{LookupIpStrategy, NameServerConfig, ResolveHosts, ResolverConfig},
    net::runtime::TokioRuntimeProvider,
};
pub(super) struct Resolver(Option<TokioResolver>, Option<app_dns::Client>);
impl Resolver {
    pub fn new(policy: Option<&settings::EncryptedDns>) -> Result<Self> {
        let Some(p) = policy else {
            return Ok(Self(None, None));
        };
        let servers = p
            .addresses
            .iter()
            .map(|&ip| match p.protocol.as_str() {
                "doh" => NameServerConfig::https(ip, p.name.as_str().into(), None),
                "dot" => NameServerConfig::tls(ip, p.name.as_str().into()),
                _ => unreachable!("validated DNS policy"),
            })
            .collect();
        let mut builder = TokioResolver::builder_with_config(
            ResolverConfig::from_name_servers(servers),
            TokioRuntimeProvider::default(),
        );
        let opts = builder.options_mut();
        opts.timeout = Duration::from_secs(2);
        opts.attempts = 2;
        opts.ip_strategy = LookupIpStrategy::Ipv4AndIpv6;
        opts.use_hosts_file = ResolveHosts::Never;
        opts.cache_size = 256;
        opts.positive_max_ttl = Some(Duration::from_secs(300));
        opts.negative_max_ttl = Some(Duration::from_secs(30));
        Ok(Self(Some(builder.build()?), None))
    }
    pub fn direct(dir: &std::path::Path, policy: Option<&settings::EncryptedDns>) -> Result<Self> {
        match app_dns::Client::load(dir)? {
            Some(c) => Ok(Self(None, Some(c))),
            None => Self::new(policy),
        }
    }
    pub async fn lookup(&self, host: &str, port: u16) -> Attempt<Vec<SocketAddr>> {
        if let Some(c) = &self.1 {
            return timed(Stage::Dns, c.resolve(host, port)).await;
        }
        let Some(r) = &self.0 else {
            return addresses(host, port).await;
        };
        if let Ok(ip) = host.parse() {
            return Ok(vec![SocketAddr::new(ip, port)]);
        }
        timed(Stage::Dns, async {
            let ips: Vec<_> = r
                .lookup_ip(format!("{host}."))
                .await?
                .iter()
                .take(8)
                .map(|ip| SocketAddr::new(ip, port))
                .collect();
            ensure!(!ips.is_empty(), "no addresses");
            Ok(ips)
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn encrypted_failure_and_literal_bypass() {
        for protocol in ["dot", "doh"] {
            let policy = settings::EncryptedDns {
                protocol: protocol.into(),
                name: "dns.invalid".into(),
                addresses: vec!["127.0.0.1".parse().unwrap()],
            };
            let r = Resolver::new(Some(&policy)).unwrap();
            assert_eq!(
                r.lookup("::1", 80).await.unwrap(),
                vec!["[::1]:80".parse::<SocketAddr>().unwrap()]
            );
            let failure = r.lookup("no-such-name.invalid", 443).await.unwrap_err();
            assert_eq!(failure.stage, Stage::Dns);
        }
    }
}
