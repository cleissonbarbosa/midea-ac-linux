# Guia de conexão · Midea AC Linux

[Início](../README.pt-BR.md) · [English](guide.md)

## Primeiro acesso

1. Abra **Midea AC Linux** no menu de aplicativos ou clique no floco de neve da barra superior e escolha **Configurar aparelho**.
2. Confira o nome do ar encontrado. Se houver mais de um, escolha o seu. Se o aparelho não aparecer, use a busca por endereço IP.
3. Se o módulo V3 pedir credenciais, selecione **SmartHome** e preencha o e-mail e a senha diretamente na janela. Ao clicar em **Autorizar e conectar**, você permite ao app autenticar sua conta e consultar a Midea para obter as chaves locais desse aparelho. **Agora não** fecha a janela sem fazer a consulta.
4. Espere o indicador **Conectado**. Compare a temperatura exibida com a do SmartHome. Experimente mudar a temperatura em 1 °C pela bandeja e observe a confirmação. Se quiser, volte ao ajuste anterior.

## Guia rápido de conexão

Clique em **Guia rápido** no topo da janela. Também é possível consultar o guia sem abrir o painel nem acessar a rede com `~/.local/bin/ar-midea --guia`.

### Como obtenho o token e a chave?

Se você usa o **SmartHome**, o app do PC solicita os dois valores à Midea quando você escolhe **Autorizar e conectar**. O token e a chave identificam o acesso local ao aparelho. Não é preciso copiá-los do celular.

Use **Token e chave locais** apenas se já tiver salvo o par hexadecimal desse mesmo ar em uma configuração anterior. Cole os valores nos campos correspondentes e clique em **Conectar pela rede local**. O código de verificação do e-mail não serve para esses campos. A opção **NetHome Plus** é para quem cadastrou o aparelho nesse serviço.

### O QR de compartilhamento funciona no PC?

O [QR de compartilhamento do SmartHome](https://www.midea.com/content/dam/midea-aem/br/climatizacao/pisoteto-e-cassette/split-cassette-4-vias-inverter-frio-r-32/Manual-do-Usu%C3%A1rio.pdf#page=31) é um convite para outro usuário do aplicativo. Ele não fornece o par de credenciais que o [protocolo local V3](https://www.home-assistant.io/integrations/midea/) exige. Não cole o convite nos campos de token ou senha. Mantenha o QR privado durante o prazo de validade.

### E se eu entrar com Apple, Google, Facebook ou X?

O app do PC não abre o login desses provedores. **Nunca informe a senha do provedor no app do PC.**

1. Confira no perfil do SmartHome o e-mail da conta que controla o ar. Se usou **Ocultar Meu E-mail** no iPhone, confira o endereço em **Ajustes → seu nome → Iniciar Sessão com a Apple → SmartHome**, conforme o [guia da Apple](https://support.apple.com/pt-br/105078).
2. Veja se o SmartHome permite definir uma senha própria. Outra possibilidade é usar **Esqueceu a senha?** na [tela de login do SmartHome](https://conteudo.midea.com.br/manuais/Manual%20do%20Usu%C3%A1rio%20_%20Midea%20AI%20ECOMASTER.pdf#page=30) com o e-mail vinculado. Essa opção pode não funcionar para contas criadas por login social.
3. Se conseguir definir uma senha, selecione **SmartHome** no PC e use o e-mail vinculado e a senha do SmartHome. Se a conta não for reconhecida, procure a **Central de ajuda** no celular antes de desvincular o ar ou criar outra conta.

![Guia rápido para quem usa login social](guia-login-social.png)

### Onde ficam as credenciais?

O app não salva a senha da conta. O token e a chave da unidade ficam no cofre do sistema, via Secret Service. Em `~/.config/ar-midea`, o arquivo `descoberta.json` registra o último aparelho encontrado ou escolhido, mesmo antes do login. O arquivo `aparelho.json` registra a unidade pareada. Ambos contêm apenas dados de identificação e conexão locais. A configuração respeita `XDG_CONFIG_HOME`. Para refazer a autorização ou esquecer o aparelho, use o botão de rede na janela principal.

## Uso diário

- Abrir a janela de novo reutiliza a mesma instância. Se houver bandeja, fechar a janela mantém o ícone ativo. **Sair** encerra o programa sem enviar comandos ao ar.
- A janela e a bandeja compartilham a última leitura confirmada. Com a conexão ativa, a consulta de estado ocorre a cada 8 segundos aproximadamente. Energia e umidade são atualizadas em intervalos maiores. Se a conexão cair, o app descarta comandos pendentes e procura a mesma unidade na rede.
- A configuração inicial pode exigir internet. Os comandos, as leituras e as tentativas de reconexão usam a rede local. O app do PC não oferece acesso remoto nem agendamentos.
- Os comandos ficam desabilitados quando o aparelho não informa suporte ou o modo atual os impede. Em **Ventilar**, não há ajuste de temperatura. Em **Automático** e **Desumidificar**, a unidade controla a velocidade.
- O ícone, o menu e a janela acompanham as cores de `~/.config/rice-theme/colors.sh`. O aplicativo lê apenas valores hexadecimais da paleta, sem executar o script. Na ausência da paleta, usa Catppuccin Mocha.

### Janela e bandeja

Estas capturas usam valores simulados do modo de demonstração.

![Controles e consumo em modo de demonstração](janela-demo.png)

![Menu da bandeja em modo de demonstração](bandeja-demo.png)

### Consumo

A potência instantânea aparece em watts. O consumo do ciclo atual e o total informado pelo aparelho aparecem em kWh. O total acumulado não representa necessariamente o mês atual. Um traço indica leitura ausente ou inválida. Confira as unidades e a escala com o SmartHome depois de parear, pois os formatos de medição dependem do módulo.

### Se a conexão falhar

Se a primeira busca falhar, o app indica **Último IP visto** quando houver um endereço salvo. Ele espera 12 segundos antes de tentar de novo no IP anterior e nas redes locais ativas. Se o roteador trocar o IP, o app reconhece a unidade pelo identificador e pela versão do protocolo. Se outro aparelho ocupar o endereço antigo, confira o nome antes de selecionar a unidade.

O status online no celular pode vir da nuvem. Confirme que o PC e o ar estão na mesma rede e que o roteador permite comunicação entre os dispositivos. Tente fechar o SmartHome temporariamente, sem sair da conta, e clique em **Procurar novamente**. [Alguns aparelhos aceitam apenas uma conexão local por vez](https://www.home-assistant.io/integrations/midea/#troubleshooting).

O app usa descoberta Midea por UDP nas portas 6445 e 20086 e conexão local por TCP na porta 6444. A busca direta aceita IPv4 privado ou local de link. Não é preciso abrir portas para a internet.

Se o cofre estiver bloqueado, desbloqueie-o na sessão do Ubuntu e escolha **Reverificar cofre**. Se o serviço da Midea rejeitar o login, confirme que a conta usada tem o aparelho cadastrado e confira o código exibido. O app não tenta fazer login sozinho em segundo plano.


## Wayland e X11

O GTK escolhe o ambiente gráfico. No Wayland, o aplicativo usa StatusNotifierItem e DBusMenu. Clique no floco de neve ou use o botão direito, conforme o painel. O menu oferece ligar e desligar, temperatura, modo, velocidade, oscilação, AI Ecomaster e Turbo. O visual segue o painel do sistema. No X11, a bandeja XEmbed exibe a janela compacta das capturas.

O KDE Plasma e os painéis com bandeja SNI ativa podem exibir o ícone. No GNOME, pode ser necessário habilitar [AppIndicator and KStatusNotifierItem Support](https://extensions.gnome.org/extension/615/appindicator-support/). No Sway ou Hyprland, ative uma bandeja, como o módulo tray do Waybar. Sem bandeja, mesmo com `--tray`, a janela abre após alguns segundos. Fechá-la nesse caso encerra o aplicativo.

Para testar o Wayland nativo, saia do app em execução e use `GDK_BACKEND=wayland ar-midea --demo`. No AppImage, substitua `ar-midea` pelo caminho do executável. Para iniciar com a sessão, mantenha o arquivo numa pasta fixa e adicione o caminho completo com `--tray` aos aplicativos de inicialização do ambiente gráfico.

## Idioma e inicialização

O botão **EN** muda o aplicativo para inglês. **PT** volta ao português. A escolha fica em `~/.config/ar-midea/language`. Para indicar o idioma de uma execução, use `ar-midea --lang pt-BR` ou `ar-midea --lang en`.

O instalador do arquivo compactado cria um atalho no menu e, por padrão, uma entrada em `~/.config/autostart/br.local.ArMidea.desktop`. O pacote Debian deixa o início automático a critério de cada usuário. Para ativá-lo após instalar o pacote Debian, execute:

```sh
mkdir -p ~/.config/autostart
cp /usr/share/doc/midea-ac-linux/autostart.desktop ~/.config/autostart/br.local.ArMidea.desktop
```

Em sessões i3, habilite o processamento de entradas XDG com `dex --autostart --environment i3` se necessário. Para desativar a inicialização automática, retire apenas a entrada do Midea da pasta de autostart.

| Comando | Resultado |
| --- | --- |
| `ar-midea --tray` | Iniciar na bandeja |
| `ar-midea --guia` | Consultar o guia sem acessar a rede |
| `ar-midea --descobrir` | Mostrar aparelhos locais sem autenticar |
| `ar-midea --descobrir IP` | Consultar somente o IPv4 informado |
| `ar-midea --demo` | Experimentar com valores simulados |

Se o comando não estiver no PATH depois da instalação pessoal, use `~/.local/bin/ar-midea`. Para atualizar, selecione **Sair** na bandeja e abra a nova versão.
