# MTProxy Evaluation (v1.0.0)

## Context
Users in censored or restricted networks frequently rely on either **SOCKS5** proxies or **Telegram MTProxy** (`dd` random-padded obfuscated2 and `ee` fake-TLS secrets). We evaluated adding native MTProxy support directly in `tdrive-telegram`.

## Findings Against `grammers-mtsender` 0.12.0
Source inspected: `https://codeberg.org/Lonami/grammers` rev `e6d80fc016a5808ee30f47ce33cf75a009a45afd` (`grammers-mtsender/src/net/tcp.rs`).

1. **Supported transport proxy:** `grammers-mtsender`'s `proxy` feature explicitly parses only `socks5://` URLs via `tokio-socks` (`Socks5Stream::connect` and `connect_with_password`) and DNS lookup via `hickory-resolver`. Any other scheme returns `io::Error("proxy scheme not supported")`.
2. **Missing MTProxy primitives:** `grammers-mtsender` does not implement:
   - MTProto `obfuscated2` AES-256-CTR header derivation with the 16-byte proxy secret (`0xdd` padded mode).
   - Fake-TLS ClientHello/ServerHello framing and HMAC validation (`0xee` secret + SNI domain mode).
   - DC ID routing bytes expected by `mtproxy` servers in the obfuscated2 init packet.
3. **Custom `TransportFactory` limitations:** While `ConnectionParams::transport` lets callers swap the MTProto framing layer (`Full`, `Intermediate`, `Abridged`), it sits *above* the TCP stream creation in `net/tcp.rs`, so it cannot override the target server address (`proxy_ip:proxy_port`) or wrap the initial fake-TLS handshake.

## Decision for v1.0.0
- Ship **first-class SOCKS5 proxy support** (with optional username/password protected by DPAPI, IPv4/IPv6/domain hosts, and a built-in **"Test connection"** probe against Telegram DC2 `149.154.167.50:443`).
- Document using a local SOCKS5 bridge (e.g., Xray, sing-box, V2Ray, or an MTProxy-to-SOCKS5 local forwarder) when users only have an `tg://proxy?...` MTProxy link.
- Keep `ProxyConfig` as a tagged enum (`#[serde(tag = "mode")]`) so a future `MtProxy` variant can be added without breaking existing config files once upstream `grammers-mtsender` adds a pluggable stream connector or MTProxy feature.

## Roadmap for Native MTProxy
If demand warrants it in v1.1+:
1. Contribute or maintain a pluggable `StreamConnector` trait in `grammers-mtsender`.
2. Implement `obfuscated2` (`dd`) and fake-TLS (`ee`) framing strictly tested against official `MTProxy` test vectors.
3. Expose `tg://proxy?server=...&port=...&secret=...` link pasting inside Step 3 of the Setup Wizard.
