//! Portuguese is the source language. Translate messages where they are displayed,
//! so changing the language doesn't reconnect the device or repeat a command.
use std::{
    env, fs, io,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};
static PORTUGUESE: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Language {
    English,
    Portuguese,
}
impl Language {
    pub fn parse(locale: &str) -> Option<Self> {
        match locale
            .trim()
            .split(['-', '_', '.', '@'])
            .next()?
            .to_ascii_lowercase()
            .as_str()
        {
            "pt" => Some(Self::Portuguese),
            "en" => Some(Self::English),
            _ => None,
        }
    }
    pub fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Portuguese => "pt-BR",
        }
    }
    pub fn use_now(self) {
        PORTUGUESE.store(self == Self::Portuguese, Ordering::Relaxed)
    }
    pub fn save(self) -> io::Result<()> {
        self.use_now();
        let file = preference().ok_or_else(|| io::Error::other("No configuration directory"))?;
        fs::create_dir_all(file.parent().unwrap())?;
        fs::write(file, self.code())
    }
}
fn preference() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("ar-midea/language"))
}
pub fn current() -> Language {
    if PORTUGUESE.load(Ordering::Relaxed) {
        Language::Portuguese
    } else {
        Language::English
    }
}
pub fn portuguese() -> bool {
    current() == Language::Portuguese
}
pub fn init() {
    let saved = preference()
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|s| Language::parse(&s));
    let system = ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .find_map(|key| {
            let value = env::var(key).ok()?;
            value.split(':').find_map(Language::parse)
        });
    saved.or(system).unwrap_or(Language::English).use_now()
}
pub fn t(text: &str) -> &str {
    if portuguese() { text } else { english(text) }
}
pub fn message(text: &str) -> String {
    if !portuguese()
        && let Some(code) = text
            .strip_prefix("A Midea recusou a solicitação (código ")
            .and_then(|s| s.split_once(')'))
            .map(|(v, _)| v)
    {
        return format!(
            "Midea declined the request (code {code}). Check your account or use local credentials."
        );
    }
    t(text).to_owned()
}
fn english(text: &str) -> &str {
    match text {
        "Bandeja indisponível." => "System tray unavailable.",
        "Frio" => "Cool",
        "Automático" | "Automática" => "Auto",
        "Desumidificar" => "Dry",
        "Ventilar" | "Só ventilação" => "Fan only",
        "Silenciosa" => "Quiet",
        "Baixa" => "Low",
        "Média" => "Medium",
        "Alta" => "High",
        "Máxima" => "Max",
        "Outro" => "Other",
        "Midea • Demonstração" => "Midea • Demo",
        "Midea • Controles rápidos" => "Midea • Quick controls",
        "Última leitura às" => "Last updated at",
        "Procurando na rede local…" => "Searching the local network…",
        "Verificando credenciais…" => "Checking credentials…",
        "Confirmando ajuste…" => "Confirming change…",
        "Removendo…" => "Removing…",
        "Atualizando…" => "Updating…",
        "Demonstração" => "Demo",
        "Procurando…" => "Searching…",
        "Rede local" => "Local network",
        "Configuração" => "Setup",
        "Conectado" => "Connected",
        "Sem conexão" => "Offline",
        "Guia rápido" => "Quick guide",
        "Conexão, login social, token e chave" => "Connection, social sign-in, token and key",
        "Conexão e aparelho" => "Device and connection",
        "Atualizar leituras" => "Refresh readings",
        "Fechar janela" => "Close window",
        "Midea · Desligado" => "Midea · Off",
        "Procurando o Midea na rede local…" => "Looking for your Midea AC on the local network…",
        "Encontre seu Midea" => "Find your Midea AC",
        "Último IP visto" => "Last known IP",
        "Wi-Fi  ·  Rede local" => "Wi-Fi  ·  Local network",
        "Procurar novamente" => "Search again",
        "Reverificar cofre" => "Check keyring again",
        "Conectar pela rede local" => "Connect locally",
        "Conecte o PC ao mesmo roteador do ar-condicionado. O PC pode usar Wi-Fi ou cabo de rede." => {
            "Connect your PC to the same router as the AC using Wi-Fi or Ethernet."
        }
        "Usar este aparelho" => "Use this device",
        "Buscar pelo endereço IP" => "Find by IP address",
        "Ex. 192.168.0.100" => "e.g. 192.168.0.100",
        "Buscar por IP" => "Find by IP",
        "Informe um endereço IPv4 da rede local." => "Enter a local IPv4 address.",
        "Conectar ao ar" => "Connect your AC",
        "Token e chave locais" => "Local token and key",
        "Mostrar ou ocultar" => "Show or hide",
        "Só as chaves do aparelho ficam salvas no cofre do Ubuntu." => {
            "Only the device credentials are saved in the system keyring."
        }
        "Autorizar e conectar" => "Authorize and connect",
        "Agora não" => "Not now",
        "Use esta opção se já tiver o token e a chave deste ar. Para obtê-los pelo app, selecione SmartHome." => {
            "Use this option if you already have a token and key for this AC. Select SmartHome to request them instead."
        }
        "Ao autorizar, o app usa sua conta e o identificador do ar para solicitar o token e a chave à Midea." => {
            "With your permission, the app uses your account and AC identifier to request a token and key from Midea."
        }
        "Token hexadecimal" => "Hexadecimal token",
        "E-mail do NetHome Plus" => "NetHome Plus email",
        "E-mail do SmartHome" => "SmartHome email",
        "Chave hexadecimal" => "Hexadecimal key",
        "Senha do NetHome Plus" => "NetHome Plus password",
        "Senha do SmartHome" => "SmartHome password",
        "Conexão do aparelho" => "Device connection",
        "A comunicação é direta pela rede local. As credenciais da unidade ficam no cofre do sistema." => {
            "The PC communicates directly with your AC over the local network. Device credentials are stored in the system keyring."
        }
        "Confira se o PC e o aparelho estão na mesma rede. O app tenta reconectar sem acessar a nuvem." => {
            "Make sure the PC and AC are on the same network. The app will try to reconnect locally."
        }
        "Voltar aos controles" => "Back to controls",
        "Tentar novamente" => "Try again",
        "Configurar credenciais novamente" => "Set up credentials again",
        "Esquecer aparelho" => "Forget device",
        "Remover os dados deste ar do PC?" => "Remove this AC’s data from your PC?",
        "O aparelho e o SmartHome continuarão funcionando. Para conectar de novo será preciso configurar o acesso local." => {
            "Your AC and SmartHome will keep working. You’ll need to set up local access again to reconnect."
        }
        "Cancelar" => "Cancel",
        "Esquecer" => "Forget",
        "Desligado" => "Off",
        "Ligado   ·   AI Ecomaster" => "On   ·   AI Ecomaster",
        "Ligado   ·   Turbo" => "On   ·   Turbo",
        "Ligado   ·   Dormir" => "On   ·   Sleep",
        "Ligado" => "On",
        "Desligar" => "Turn off",
        "Ligar" => "Turn on",
        "Diminuir temperatura" => "Lower temperature",
        "Aumentar temperatura" => "Raise temperature",
        "Temperatura desejada" => "Target temperature",
        "Atual" => "Current",
        "Modo" => "Mode",
        "Velocidade" => "Fan speed",
        "Dormir" => "Sleep",
        "Visor LED" => "LED display",
        "Som" => "Sound",
        "Oscilar" => "Swing",
        "Indisponível nesta unidade" => "Not supported by this device",
        "Ligue o ar para usar" => "Turn on the AC first",
        "Indisponível neste modo" => "Unavailable in this mode",
        "Desativar" => "Disable",
        "Ativar" => "Enable",
        "TEMPERATURA DESEJADA" => "TARGET TEMPERATURE",
        "VENTILAÇÃO" => "FAN ONLY",
        "Ambiente" => "Indoor",
        "Externa" => "Outdoor",
        "Umidade" => "Humidity",
        "Climatização" => "Climate controls",
        "Posição 1" => "Position 1",
        "Posição 2" => "Position 2",
        "Posição 3" => "Position 3",
        "Posição 4" => "Position 4",
        "Posição 5" => "Position 5",
        "Direção" => "Air direction",
        "Energia" => "Energy",
        "Última leitura" => "Last reading",
        "Leitura indisponível" => "Reading unavailable",
        "Valores simulados" => "Simulated data",
        "Dados do aparelho" => "Device readings",
        "Potência agora" => "Current power",
        "Ciclo atual" => "Current cycle",
        "Consumo acumulado" => "Total energy",
        "Simulação local · Nenhum comando será enviado" => {
            "Local demo · No commands will be sent"
        }
        "Código do aparelho" => "Device code",
        "Confira o filtro do aparelho" => "Check the AC filter",
        "Conecte o aparelho para usar os controles rápidos." => {
            "Connect your AC to use quick controls."
        }
        "Procurando o ar na rede local…" => "Looking for the AC on the local network…",
        "Escolha um aparelho na rede local." => "Choose a device on the local network.",
        "Sem conexão com o aparelho." => "The AC is offline.",
        "Abrir aplicativo" => "Open app",
        "Configurar aparelho" => "Set up device",
        "Sair" => "Quit",
        "Qual conta devo usar?" => "Which account should I use?",
        "Uso login social. Como conectar?" => "I use social sign-in. How do I connect?",
        "Como obter o token e a chave?" => "How do I get the token and key?",
        "Login social" => "Social sign-in",
        "Token e chave" => "Token and key",
        "O app busca as chaves para você" => "The app can fetch the keys for you",
        "No celular" => "On your phone",
        "Abra o SmartHome e confira qual conta controla o ar. Se você entra por outra plataforma, veja a aba Login social." => {
            "Open SmartHome and check which account controls the AC. If you sign in through another service, see Social sign-in."
        }
        "No PC" => "On your PC",
        "Selecione SmartHome e digite o e-mail e a senha dessa conta. Use NetHome Plus somente se o ar estiver cadastrado nesse serviço." => {
            "Select SmartHome and enter that account’s email and password. Use NetHome Plus only if the AC is registered with that service."
        }
        "Autorize a consulta" => "Authorize the request",
        "Clique em Autorizar e conectar. O app pede o token e a chave à Midea e testa a conexão com o ar. Aguarde o indicador Conectado." => {
            "Select Authorize and connect. The app requests a token and key from Midea, then tests the local connection. Wait for Connected."
        }
        "A senha da conta não é salva. O par de chaves fica no cofre do Ubuntu para os próximos acessos pela rede local." => {
            "Your account password is never saved. The system keyring stores the device credentials for future local connections."
        }
        "Entrei com Apple, Google, Facebook ou X" => {
            "I signed in with Apple, Google, Facebook or X"
        }
        "Confira o e-mail vinculado" => "Check your linked email",
        "No perfil do SmartHome, veja o e-mail da conta que controla o ar. Se usou Ocultar Meu E-mail, confira no iPhone em Ajustes → seu nome → Iniciar Sessão com a Apple → SmartHome." => {
            "Check the email on your SmartHome profile. If you used Hide My Email on iPhone, open Settings → your name → Sign in with Apple → SmartHome."
        }
        "Verifique se pode criar uma senha" => "Check if you can set a password",
        "Procure a opção de definir senha no SmartHome. Na tela de login, você também pode tentar “Esqueceu a senha?” com o e-mail vinculado." => {
            "Look for a password option in SmartHome. You can also try Forgot password on the sign-in screen with the linked email."
        }
        "Volte ao PC" => "Back on your PC",
        "Use o e-mail e a senha do SmartHome. Se a recuperação falhar, consulte a Central de ajuda do SmartHome sem desvincular o ar." => {
            "Use your SmartHome email and password. If recovery fails, contact SmartHome support and keep your AC linked."
        }
        "Este app de PC não faz login social direto. Nunca digite aqui a senha da Apple, do Google, do Facebook ou do X." => {
            "This desktop app does not support direct social sign-in. Never enter your Apple, Google, Facebook or X password here."
        }
        "Ainda não tenho as chaves" => "I don’t have the keys yet",
        "Selecione SmartHome na tela de conexão e clique em Autorizar e conectar após preencher a conta. O app busca os dois valores e os guarda sem exibi-los." => {
            "Choose SmartHome, enter your account details and select Authorize and connect. The app requests both values and saves them without displaying them."
        }
        "Já tenho os dois valores" => "I already have both values",
        "Se você guardou as chaves deste mesmo ar em uma configuração anterior, escolha Token e chave locais. Cole cada valor hexadecimal no campo correspondente." => {
            "If you kept credentials from a previous setup of this AC, select Local token and key. Paste each hexadecimal value into its field."
        }
        "Conecte pela rede local" => "Connect locally",
        "Clique em Conectar pela rede local para testar o par sem consultar a Midea. Se não funcionar, confira se os dois valores pertencem a este aparelho." => {
            "Choose Connect locally to test these values without contacting Midea. Check that they both belong to this unit if the connection fails."
        }
        "O token e a chave são credenciais do aparelho. Mantenha os dois em segredo. O código de verificação recebido por e-mail não substitui nenhum deles." => {
            "Keep both device credentials private. The email verification code cannot be used as a token or key."
        }
        "Midea • Guia rápido" => "Midea • Quick guide",
        "GUIA RÁPIDO  /  CONEXÃO" => "QUICK GUIDE  /  CONNECTION",
        "Voltar ao app" => "Back to app",
        "Fechar guia" => "Close guide",
        "Não foi possível acessar o cofre do Ubuntu." => {
            "The system keyring could not be accessed."
        }
        "Desbloqueie o cofre do Ubuntu e tente novamente." => {
            "Unlock the system keyring and try again."
        }
        "Credenciais locais inválidas." => "Invalid local credentials.",
        "Desbloqueie o cofre do Ubuntu para salvar as credenciais." => {
            "Unlock the system keyring to save the device credentials."
        }
        "Diretório de configurações indisponível." => "Configuration directory unavailable.",
        "O IP informado não respondeu. Vou repetir a busca na rede local." => {
            "No response at this IP. The app will search the local network again."
        }
        "O ar ainda não respondeu. Nova busca automática em 12 segundos." => {
            "The AC has not responded yet. Searching again in 12 seconds."
        }
        "O ar anterior não respondeu. Confirme se deseja escolher outra unidade." => {
            "Your previous AC did not respond. Confirm whether you want to select a different one."
        }
        "Aparelho encontrado. Não consegui guardar o IP no PC." => {
            "Device found. The IP address could not be saved."
        }
        "Escolha um aparelho." => "Choose a device.",
        "Inicie a configuração novamente." => "Restart setup.",
        "Primeiro procure o aparelho." => "Find your AC first.",
        "Este aparelho não precisa da nuvem." => "This device does not require cloud access.",
        "Desbloqueie o cofre para remover as credenciais." => {
            "Unlock the keyring to remove the credentials."
        }
        "Aparelho removido deste PC." => "Device removed from this PC.",
        "Conectado. Não foi possível salvar o endereço no PC." => {
            "Connected. The address could not be saved."
        }
        "A unidade não respondeu. Aguardando a reconexão na rede local." => {
            "No reply from the AC. Waiting for a local connection."
        }
        "Sem conexão. Comando descartado." => "Offline. Command discarded.",
        "A conexão foi encerrada." => "Connection closed.",
        "O modo mudou. Confira os controles disponíveis." => {
            "The mode changed. Check the available controls."
        }
        "O aparelho não confirmou o ajuste. Exibindo a leitura atual." => {
            "Change not confirmed. Showing the current reading."
        }
        "Sem resposta do ar. Tentando reconectar pela rede local." => {
            "The AC did not respond. Reconnecting locally."
        }
        "Token inválido." => "Invalid token.",
        "Chave inválida." => "Invalid key.",
        "Confira o tamanho do token e da chave." => "Check the token and key lengths.",
        "Informe um IPv4 da rede local." | "Informe um endereço IPv4 local." => {
            "Enter a local IPv4 address."
        }
        "Não foi possível abrir a busca local." => "Could not start local discovery.",
        "Rede local indisponível. A busca será repetida." => {
            "Local network unavailable. Discovery will be retried."
        }
        "Resposta de busca inválida" => "Invalid discovery response",
        "Resposta desconhecida" => "Unknown response",
        "Resposta incompleta" => "Incomplete response",
        "O aparelho não é um ar-condicionado." => "This device is not an air conditioner.",
        "Endereço Midea inválido." => "Invalid Midea address.",
        "Pacote V2 inválido." => "Invalid V2 packet.",
        "Resposta de outra unidade." => "Response from a different unit.",
        "Resposta V2 corrompida." => "Corrupted V2 response.",
        "Tamanho V3 inválido." => "Invalid V3 size.",
        "Resposta V3 inesperada." => "Unexpected V3 response.",
        "Resposta V3 corrompida." => "Corrupted V3 response.",
        "Resposta V3 incompleta." => "Incomplete V3 response.",
        "Resposta V3 inválida." => "Invalid V3 response.",
        "Resposta V2 inválida." => "Invalid V2 response.",
        "Tamanho de resposta inválido." => "Invalid response length.",
        "Endereço inválido." => "Invalid address.",
        "O ar não respondeu na rede local." => "No response from the AC on the local network.",
        "Esta unidade precisa de uma chave." => "This unit requires a key.",
        "A unidade recusou a autenticação." => "Device authentication failed.",
        "A chave não corresponde ao aparelho." => "The key does not match this AC.",
        "O aparelho não confirmou o comando." => "The AC did not confirm the command.",
        "Formato de consulta inválido." => "Invalid request format.",
        "A Midea não respondeu. Verifique a internet e tente de novo." => {
            "Midea did not respond. Check your internet connection and try again."
        }
        "O serviço da Midea está indisponível." => "The Midea service is unavailable.",
        "Resposta inesperada da Midea." => "Unexpected response from Midea.",
        "A Midea não reconheceu a conta." => "Midea did not recognize this account.",
        "Não foi possível iniciar a sessão na Midea." => "Unable to sign in to Midea.",
        "A Midea não enviou as credenciais." => "Midea did not return any credentials.",
        "Não há credencial para este aparelho na conta selecionada." => {
            "No credentials found for this device in the selected account."
        }
        "Preencha o e-mail e a senha." => "Enter your email and password.",
        "Quadro do aparelho inválido." => "Invalid frame from the AC.",
        "Dados do aparelho corrompidos." => "Corrupted AC data.",
        "Recursos não informados" => "Device capabilities unavailable",
        "Recursos incompletos" => "Incomplete device capabilities",
        "Recurso truncado" => "Truncated device capability",
        "Estado do ar incompleto." => "Incomplete AC status.",
        "Função indisponível no modo atual." => "Feature unavailable in this mode.",
        "AI Ecomaster indisponível." => "AI Ecomaster unavailable.",
        "O aparelho informou um modo ou uma temperatura incompatível. Atualize os dados." => {
            "The AC reported an unsupported mode or temperature. Refresh the readings."
        }
        "Opção desconhecida. Use --help." => "Unknown option. Use --help.",
        "Idioma inválido. Use en ou pt-BR." => "Invalid language. Use en or pt-BR.",
        "Não foi possível salvar o idioma." => "Unable to save language preference.",
        _ => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recognizes_locale_variants() {
        for value in ["pt", "pt_BR.UTF-8", "pt-PT", "pt-BR"] {
            assert_eq!(Language::parse(value), Some(Language::Portuguese))
        }
        assert_eq!(Language::parse("en_GB"), Some(Language::English));
        assert_eq!(Language::parse("fr"), None);
    }
    #[test]
    fn all_modes_and_speeds_are_translated() {
        for &(_, v) in crate::ac::MODES.iter().chain(crate::ac::SPEEDS) {
            assert_ne!(english(v), v)
        }
    }
}
