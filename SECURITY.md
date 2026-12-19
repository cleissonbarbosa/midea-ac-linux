# Security · Segurança

Report suspected vulnerabilities through [GitHub private vulnerability reporting](https://github.com/cleissonbarbosa/midea-ac-linux/security/advisories/new). Include the release, affected feature, impact and a minimal reproduction with invented values. Do not use public issues for vulnerabilities.

Para informar uma possível vulnerabilidade, [envie um relato privado pelo GitHub](https://github.com/cleissonbarbosa/midea-ac-linux/security/advisories/new). Inclua a versão, o impacto e passos de reprodução usando dados fictícios.

## Keep private · Mantenha em sigilo

Never upload your account email or password, QR codes, token, key, device ID, serial number, IP or MAC address, Wi-Fi name, debug traffic or files from the application configuration directory. Use demo mode for screenshots.

Não publique e-mail, senha, QR de convite, token, chave, identificadores do dispositivo, número de série, IP, MAC, nome da rede, capturas de tráfego ou arquivos de configuração. Para imagens, use o modo de demonstração.

## Protocol and storage

The app communicates with devices on the local network. V3 cloud pairing requires explicit consent. User tokens and keys are stored through the system keyring. The application constants in `src/cloud.rs` and `src/lan.rs` come from the public [msmart-ng protocol implementation](https://github.com/mill1000/midea-msmart/tree/2026.11.1/msmart). They are shared protocol values, not a user account. Never replace them with personal credentials.

Normal operation does not require inbound internet access or port forwarding. Only install releases from this repository and compare their checksums before use.
