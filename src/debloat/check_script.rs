//! `scripts/controlla-tweakdesk.ps1` controlla sul Windows installato le voci del catalogo.
//! È generato da qui (modello + catalogo); il test fallisce se non è aggiornato.
//! Per rigenerarlo: `TWEAKDESK_RIGENERA=1 cargo test check_script`.

use crate::debloat::catalog::{Act, ITEMS};

const MODEL: &str = include_str!("../../scripts/controlla.modello.ps1");

/// Stringa PowerShell fra apici; anche gli apostrofi tipografici valgono come apici.
fn q(s: &str) -> String {
    let mut out = String::from("'");
    for c in s.chars() {
        if matches!(c, '\'' | '\u{2018}' | '\u{2019}') {
            out.push(c);
        }
        out.push(c);
    }
    out.push('\'');
    out
}

fn act(a: &Act) -> String {
    match a {
        Act::Appx(p) => format!("@{{ t = 'appx'; n = {} }}", q(p)),
        Act::Reg {
            key, name, data, ..
        } => format!(
            "@{{ t = 'reg'; k = {}; n = {}; d = {} }}",
            q(key),
            q(name),
            q(data)
        ),
        Act::RegDel { key, name } => {
            format!("@{{ t = 'regdel'; k = {}; n = {} }}", q(key), q(name))
        }
        Act::Svc { name, start } => format!("@{{ t = 'svc'; n = {}; d = {start} }}", q(name)),
        Act::Task(p) => format!("@{{ t = 'task'; n = {} }}", q(p)),
        Act::Feature(f) => format!("@{{ t = 'feature'; n = {} }}", q(f)),
        Act::Capability(c) => format!("@{{ t = 'capability'; n = {} }}", q(c)),
        Act::Delete(p) => format!("@{{ t = 'delete'; n = {} }}", q(p)),
        Act::Cmd("powercfg", _) => "@{ t = 'powerplan'; n = 'piano energetico' }".into(),
        Act::Cmd(program, args) => format!(
            "@{{ t = 'altro'; n = {} }}",
            q(&format!("{program} {}", args.join(" ")))
        ),
        Act::ResetBase => "@{ t = 'altro'; n = 'pulizia dei componenti (ResetBase)' }".into(),
    }
}

/// Lo script completo.
fn generate() -> String {
    let mut list = String::from("$Voci = @(\n");
    let mut items: Vec<_> = ITEMS.iter().collect();
    items.sort_by_key(|i| i.group as usize);
    for i in items {
        // Windows 11 protegge TaskbarDa anche dall'amministratore: non si conta.
        let acts: Vec<String> = i
            .acts
            .iter()
            .filter(|a| !matches!(a, Act::Reg { name: "TaskbarDa", .. }))
            .map(act)
            .collect();
        list.push_str(&format!(
            "    @{{ id = {}; gruppo = {}; livello = {}; nome = {}; azioni = @(\n        {}\n    ) }}\n",
            q(i.id),
            q(i.group.title()),
            q(&format!("{:?}", i.level)),
            q(i.label),
            acts.join("\n        ")
        ));
    }
    list.push_str(")\n");
    // con il BOM: Windows PowerShell 5.1 altrimenti legge gli accenti come ANSI
    let body = MODEL.replace("\r\n", "\n").replace("@@CATALOGO@@\n", &list);
    format!("\u{feff}{body}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_script_is_up_to_date_and_covers_every_item() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/controlla-tweakdesk.ps1");
        let want = generate();
        if std::env::var_os("TWEAKDESK_RIGENERA").is_some() {
            std::fs::write(path, &want).unwrap();
        }
        let have = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
        assert_eq!(have, want, "rigenera con TWEAKDESK_RIGENERA=1");
        for i in ITEMS {
            assert!(want.contains(&format!("nome = {}", q(i.label))), "{}", i.id);
        }
        assert_eq!(q("l'a"), "'l''a'");
    }
}
