//! Opening a TCP port in the Kindle's firewall, for the SSH server
//! (platform/ssh.rs) and Wi-Fi transfer (transfer/). KOReader's exact rules:
//! INPUT for new and established connections to the port, OUTPUT for the
//! replies, with `-m state` where older kernels lack `conntrack`
//! (`verso_mdns::iptables`). The launcher removes port 80's the same way
//! after a crash. Calibre's discovery reply comes in on a UDP port
//! (`set_udp`), KOReader's rule for its own.
//!
//! Kobo's firmware is thought to block nothing coming in (unchecked), so
//! there Verso adds rules only when `iptables -L INPUT` shows a block,
//! checked once per run (`needed`).

#[cfg(any(feature = "kindle", feature = "kobo"))]
use std::process::{Command, Stdio};

/// Whether ports have to be opened: always on a Kindle; on a Kobo only when
/// the INPUT chain drops or rejects something.
#[cfg(any(feature = "kindle", feature = "kobo"))]
pub fn needed() -> bool {
    #[cfg(feature = "kindle")]
    return true;
    #[cfg(feature = "kobo")]
    {
        static NEEDED: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
            let listing = Command::new("iptables")
                .args(["-L", "INPUT", "-n"])
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned());
            let needed = listing.as_deref().is_some_and(blocks_inbound);
            log::info!(
                "firewall: {}",
                match (&listing, needed) {
                    (None, _) => "no iptables; nothing to open",
                    (Some(_), false) => "INPUT accepts everything; nothing to open",
                    (Some(_), true) => "INPUT blocks connections; ports are opened",
                }
            );
            needed
        });
        *NEEDED
    }
}

/// Whether an `iptables -L INPUT -n` listing drops or rejects anything: a
/// policy other than ACCEPT, or a DROP or REJECT rule.
#[cfg(any(feature = "kobo", test))]
fn blocks_inbound(listing: &str) -> bool {
    listing.lines().any(|line| {
        if let Some(rest) = line.strip_prefix("Chain INPUT (policy ") {
            return !rest.starts_with("ACCEPT");
        }
        matches!(line.split_whitespace().next(), Some("DROP" | "REJECT"))
    })
}

/// Adds both rules, one copy each, or removes every copy of each.
#[cfg(any(feature = "kindle", feature = "kobo"))]
pub fn set(port: u16, open: bool) {
    use verso_mdns::iptables;
    if !needed() {
        return;
    }
    let rules = [
        [
            format!("INPUT -p tcp --dport {port} -m conntrack --ctstate NEW,ESTABLISHED -j ACCEPT"),
            format!("INPUT -p tcp --dport {port} -m state --state NEW,ESTABLISHED -j ACCEPT"),
        ],
        [
            format!("OUTPUT -p tcp --sport {port} -m conntrack --ctstate ESTABLISHED -j ACCEPT"),
            format!("OUTPUT -p tcp --sport {port} -m state --state ESTABLISHED -j ACCEPT"),
        ],
    ];
    for variants in &rules {
        let variants = variants.each_ref().map(String::as_str);
        if open {
            if !iptables::ensure(&variants) {
                log::warn!("couldn't open port {port} in the firewall");
            }
        } else {
            iptables::remove(&variants);
        }
    }
}

/// Adds the rule letting UDP datagrams in to `port`, one copy, or removes
/// every copy. KOReader's calibre rule without its `-i wlan0`: a Kobo's
/// interface varies, and the launcher removes the same text.
#[cfg(any(feature = "kindle", feature = "kobo"))]
pub fn set_udp(port: u16, open: bool) {
    use verso_mdns::iptables;
    if !needed() {
        return;
    }
    let rule = format!("INPUT -p udp --dport {port} -j ACCEPT");
    if open {
        if !iptables::ensure(&[&rule]) {
            log::warn!("couldn't open UDP port {port} in the firewall");
        }
    } else {
        iptables::remove(&[&rule]);
    }
}

/// Packets the port's INPUT rule has let in since it was added. Read before
/// closing the port: none at all means nothing from another device reached
/// the Kindle (a network that keeps devices apart, or the wrong network).
/// None where no rule was added.
#[cfg(any(feature = "kindle", feature = "kobo"))]
pub fn packets_in(port: u16) -> Option<u64> {
    if !needed() {
        return None;
    }
    let output = Command::new("iptables")
        .args(["-L", "INPUT", "-n", "-v", "-x"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    output.status.success().then(|| packets_from(&String::from_utf8_lossy(&output.stdout), port)).flatten()
}

/// The packet counts of every rule accepting TCP to `port`, added up, from
/// `iptables -L INPUT -n -v -x`: "pkts bytes target prot opt in out source
/// destination" and the match, such as "tcp dpt:80 ctstate NEW,ESTABLISHED".
fn packets_from(listing: &str, port: u16) -> Option<u64> {
    let dport = format!("dpt:{port}");
    listing
        .lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split_whitespace().collect();
            let ours =
                fields.get(2) == Some(&"ACCEPT") && fields.get(3) == Some(&"tcp") && fields.contains(&dport.as_str());
            if ours { fields[0].parse::<u64>().ok() } else { None }
        })
        .reduce(|a, b| a + b)
}

#[cfg(test)]
mod tests {
    #[test]
    fn counts_the_packets_the_ports_rules_let_in() {
        let listing = "Chain INPUT (policy DROP 310 packets, 40112 bytes)
    pkts      bytes target     prot opt in     out     source               destination
    1520   103264 ACCEPT     all  --  lo     *       0.0.0.0/0            0.0.0.0/0
      12      720 ACCEPT     tcp  --  *      *       0.0.0.0/0            0.0.0.0/0            tcp dpt:80 ctstate NEW,ESTABLISHED
       3      180 ACCEPT     tcp  --  *      *       0.0.0.0/0            0.0.0.0/0            tcp dpt:80 state NEW,ESTABLISHED
       9      540 ACCEPT     tcp  --  *      *       0.0.0.0/0            0.0.0.0/0            tcp dpt:8080 ctstate NEW,ESTABLISHED
       5      900 ACCEPT     udp  --  wlan0  *       0.0.0.0/0            0.0.0.0/0            udp dpt:5353
";
        assert_eq!(super::packets_from(listing, 80), Some(15));
        assert_eq!(super::packets_from(listing, 2222), None);
    }

    #[test]
    fn a_kobo_opens_ports_only_when_input_blocks_something() {
        let open = "Chain INPUT (policy ACCEPT)\ntarget     prot opt source               destination\n";
        assert!(!super::blocks_inbound(open));
        assert!(!super::blocks_inbound(&format!("{open}ACCEPT     all  --  0.0.0.0/0            0.0.0.0/0\n")));
        assert!(super::blocks_inbound(&format!("{open}DROP       tcp  --  0.0.0.0/0            0.0.0.0/0\n")));
        assert!(super::blocks_inbound(&format!(
            "{open}REJECT     all  --  0.0.0.0/0            0.0.0.0/0  reject-with icmp-port-unreachable\n"
        )));
        assert!(super::blocks_inbound(
            "Chain INPUT (policy DROP)\ntarget     prot opt source               destination\n"
        ));
        assert!(!super::blocks_inbound(""), "nothing listed");
    }
}
