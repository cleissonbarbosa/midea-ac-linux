//! Local help only. This view has no access to the login fields or the network worker.
use super::{add, button, center, col, grow, label, note, row, style};
use crate::i18n::t;
use gtk::{Align, gdk, prelude::*};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Topic {
    Account,
    Social,
    Keys,
}

struct Page {
    title: &'static str,
    steps: [(&'static str, &'static str); 3],
    tip: &'static str,
}

impl Topic {
    pub(super) fn for_method(method: Option<u32>) -> Self {
        match method {
            Some(2) => Self::Keys,
            Some(1) => Self::Account,
            _ => Self::Social,
        }
    }

    pub(super) fn prompt(self) -> &'static str {
        match self {
            Self::Account => "Qual conta devo usar?",
            Self::Social => "Uso login social. Como conectar?",
            Self::Keys => "Como obter o token e a chave?",
        }
    }

    fn tab(self) -> &'static str {
        match self {
            Self::Account => "SmartHome",
            Self::Social => "Login social",
            Self::Keys => "Token e chave",
        }
    }

    fn page(self) -> Page {
        match self {
            Self::Account => Page {
                title: "O app busca as chaves para você",
                steps: [
                    (
                        "No celular",
                        "Abra o SmartHome e confira qual conta controla o ar. Se você entra por outra plataforma, veja a aba Login social.",
                    ),
                    (
                        "No PC",
                        "Selecione SmartHome e digite o e-mail e a senha dessa conta. Use NetHome Plus somente se o ar estiver cadastrado nesse serviço.",
                    ),
                    (
                        "Autorize a consulta",
                        "Clique em Autorizar e conectar. O app pede o token e a chave à Midea e testa a conexão com o ar. Aguarde o indicador Conectado.",
                    ),
                ],
                tip: "A senha da conta não é salva. O par de chaves fica no cofre do Ubuntu para os próximos acessos pela rede local.",
            },
            Self::Social => Page {
                title: "Entrei com Apple, Google, Facebook ou X",
                steps: [
                    (
                        "Confira o e-mail vinculado",
                        "No perfil do SmartHome, veja o e-mail da conta que controla o ar. Se usou Ocultar Meu E-mail, confira no iPhone em Ajustes → seu nome → Iniciar Sessão com a Apple → SmartHome.",
                    ),
                    (
                        "Verifique se pode criar uma senha",
                        "Procure a opção de definir senha no SmartHome. Na tela de login, você também pode tentar “Esqueceu a senha?” com o e-mail vinculado.",
                    ),
                    (
                        "Volte ao PC",
                        "Use o e-mail e a senha do SmartHome. Se a recuperação falhar, consulte a Central de ajuda do SmartHome sem desvincular o ar.",
                    ),
                ],
                tip: "Este app de PC não faz login social direto. Nunca digite aqui a senha da Apple, do Google, do Facebook ou do X.",
            },
            Self::Keys => Page {
                title: "Como obter o token e a chave?",
                steps: [
                    (
                        "Ainda não tenho as chaves",
                        "Selecione SmartHome na tela de conexão e clique em Autorizar e conectar após preencher a conta. O app busca os dois valores e os guarda sem exibi-los.",
                    ),
                    (
                        "Já tenho os dois valores",
                        "Se você guardou as chaves deste mesmo ar em uma configuração anterior, escolha Token e chave locais. Cole cada valor hexadecimal no campo correspondente.",
                    ),
                    (
                        "Conecte pela rede local",
                        "Clique em Conectar pela rede local para testar o par sem consultar a Midea. Se não funcionar, confira se os dois valores pertencem a este aparelho.",
                    ),
                ],
                tip: "O token e a chave são credenciais do aparelho. Mantenha os dois em segredo. O código de verificação recebido por e-mail não substitui nenhum deles.",
            },
        }
    }
}

pub(super) fn show(parent: Option<&gtk::ApplicationWindow>, start: Topic) {
    let dialog = gtk::Dialog::new();
    dialog.set_title(t("Midea • Guia rápido"));
    dialog.set_type_hint(gdk::WindowTypeHint::Dialog);
    dialog.set_resizable(false);
    dialog.set_decorated(false);
    if let Some(win) = parent {
        dialog.set_transient_for(Some(win));
        dialog.set_destroy_with_parent(true);
        dialog.set_modal(true);
        dialog.set_position(gtk::WindowPosition::CenterOnParent);
    } else {
        dialog.set_position(gtk::WindowPosition::Center);
    }
    let body = col(16);
    style(&body, "guide");
    let heading = row(8);
    grow(&heading, &label("GUIA RÁPIDO  /  CONEXÃO", "kicker"));
    let close = button(
        if parent.is_some() {
            "Voltar ao app"
        } else {
            "Fechar guia"
        },
        "bare",
    );
    let weak = dialog.downgrade();
    close.connect_clicked(move |_| {
        if let Some(dialog) = weak.upgrade() {
            dialog.response(gtk::ResponseType::Close);
        }
    });
    add(&heading, &close);
    add(&body, &heading);

    let stack = gtk::Stack::new();
    let tabs = gtk::StackSwitcher::new();
    style(&tabs, "guide-tabs");
    tabs.set_homogeneous(true);
    for topic in [Topic::Account, Topic::Social, Topic::Keys] {
        let page = topic.page();
        let panel = col(15);
        add(&panel, &label(page.title, "title"));
        for (i, (title, text)) in page.steps.iter().enumerate() {
            let line = row(11);
            let number = label(&(i + 1).to_string(), "step");
            center(&number);
            number.set_xalign(0.5);
            number.set_valign(Align::Start);
            number.set_size_request(26, 26);
            add(&line, &number);
            let copy = col(4);
            add(&copy, &label(title, "head"));
            grow(&copy, &note(text, "text", 57));
            grow(&line, &copy);
            add(&panel, &line);
        }
        let tip = note(page.tip, "tip", 60);
        tip.set_valign(Align::End);
        grow(&panel, &tip);
        stack.add_titled(&panel, topic.tab(), t(topic.tab()));
    }
    tabs.set_stack(Some(&stack));
    add(&body, &tabs);
    grow(&body, &stack);
    dialog.content_area().add(&body);
    dialog.show_all();
    stack.set_visible_child_name(start.tab());
    dialog.run();
    dialog.close();
}

#[cfg(test)]
mod tests {
    use super::Topic;

    #[test]
    fn help_matches_the_selected_connection_method() {
        assert_eq!(Topic::for_method(Some(0)), Topic::Social);
        assert_eq!(Topic::for_method(Some(1)), Topic::Account);
        assert_eq!(Topic::for_method(Some(2)), Topic::Keys);
    }
}
