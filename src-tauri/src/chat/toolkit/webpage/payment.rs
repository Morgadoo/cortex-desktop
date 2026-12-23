//! The stop before a payment on a website, for a run that acts there by itself (change
//! `automatic-scope-unattended`). Before each click and each Enter the page is asked what the step
//! would press: the words on it, and whether it sends a form that takes a payment card. It is a
//! stop for the ordinary case and no promise, since a page can call its button anything.

use serde_json::{json, Value};

/// What the step presses, as the page shows it: `[the words on it, whether its form takes a
/// card]`, or null for a step that finds nothing. Enter sends the form of the field it is pressed
/// in, with that form's button. What somebody typed in a field says nothing about the button.
const LOOK: &str = r#"((el, enter) => {
  if (!el) return null;
  let b = el.closest('button,a,input,textarea,select,summary,label,[role=button]') || el;
  if (b.tagName === 'LABEL' && b.control) b = b.control;
  const field = e => ['TEXTAREA', 'SELECT'].includes(e.tagName) || (e.tagName === 'INPUT' && !['submit', 'button', 'image'].includes(e.type));
  const form = b.form || b.closest('form');
  let sends = !field(b);
  if (enter && !['BUTTON', 'A'].includes(b.tagName)) {
    sends = !!form;
    b = form && [...form.elements].find(e => ['submit', 'image'].includes(e.type));
  }
  if (!sends) return JSON.stringify(['', false]);
  const said = !b ? [] : [b.innerText, b.tagName === 'INPUT' ? b.value : '', b.getAttribute('aria-label'), b.title, b.getAttribute('alt'),
    ...[...b.querySelectorAll('img[alt]')].map(i => i.alt)];
  const link = !!b && b.tagName === 'A' && !!b.getAttribute('href');
  const around = form || (link ? null : document);
  const shown = e => { const r = e.getBoundingClientRect(); return r.width > 10 && r.height > 10; };
  const at = f => { try { return new URL(f.src).hostname; } catch (e) { return ''; } };
  const card = !!around && ([...around.querySelectorAll('[autocomplete*="cc-" i],input[name*="cvc" i],input[name*="cvv" i]')].some(shown)
    || [...around.querySelectorAll('iframe')].some(f => shown(f) && SERVICES.some(s => at(f) === s || at(f).endsWith('.' + s))));
  return JSON.stringify([said.filter(Boolean).join('\n').slice(0, 300), card]);
})"#;

/// What the model is told where a run stops.
pub(super) const STOPPED: &str = "This step pays or orders something, which a run that nobody \
    watches does not do. The person has to do it. Do not try it another way; say what is left.";

/// Services whose frames hold the card field of a page. Not those whose frames are a button of
/// their own, which many ordinary shop pages show.
const SERVICES: &[&str] = &[
    "stripe.com",
    "adyen.com",
    "braintreegateway.com",
    "squarecdn.com",
    "squareup.com",
    "checkout.com",
    "mollie.com",
    "worldpay.com",
    "authorize.net",
];

/// Words that say by themselves that a button pays or orders, in the app's languages, as
/// [`words`] writes them.
const PAYS: &[&str] = &[
    "pay",
    "paypal",
    "buy",
    "donate",
    // Portuguese and Spanish.
    "pagar",
    "comprar",
    "encomendar",
    "doar",
    "donar",
    "payer",
    "acheter",
    "commander",
    "bezahlen",
    "kaufen",
    "bestellen",
    "spenden",
    "zahlungspflichtig",
    "kostenpflichtig",
    "ادفع",
    "اشتر",
    "اشتري",
    "شراء",
    "تبرع",
];

/// Words that say so side by side, in either order: what is done, and what it is done to.
const TOGETHER: &[(&[&str], &[&str])] = &[
    (
        &[
            "place", "submit", "confirm", "complete", "finish", "make", "now",
        ],
        &["order", "payment", "purchase", "donation"],
    ),
    (
        &[
            "finalizar",
            "concluir",
            "confirmar",
            "completar",
            "fazer",
            "efetuar",
            "hacer",
            "realizar",
            "tramitar",
        ],
        &[
            "encomenda",
            "pedido",
            "compra",
            "pagamento",
            "pago",
            "doacao",
            "donativo",
            "donacion",
        ],
    ),
    (
        &[
            "passer",
            "confirmer",
            "valider",
            "finaliser",
            "terminer",
            "effectuer",
            "regler",
            "faire",
        ],
        &["commande", "paiement", "achat", "don"],
    ),
    (
        &[
            "abschicken",
            "absenden",
            "aufgeben",
            "abschliessen",
            "bestatigen",
            "ausfuhren",
        ],
        &["bestellung", "kauf", "zahlung", "spende"],
    ),
    (&["jetzt", "mit"], &["zahlen"]),
    (
        &["اتمام", "اكمال", "تاكيد", "الان"],
        &["الطلب", "الدفع", "الشراء", "اطلب", "التبرع"],
    ),
];

/// Small words that stand between the two.
const BETWEEN: &[&str] = &[
    "the", "your", "my", "a", "an", "o", "os", "as", "um", "uma", "meu", "minha", "teu", "tua",
    "el", "la", "un", "una", "mi", "tu", "su", "le", "les", "une", "ma", "mon", "votre", "die",
    "den", "meine", "ihre", "deine",
];

/// The words of a label: lower case and without accents, so that each is written one way.
fn words(label: &str) -> Vec<String> {
    let mut plain = String::new();
    for c in label.chars().flat_map(char::to_lowercase) {
        match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => plain.push('a'),
            'é' | 'è' | 'ê' | 'ë' => plain.push('e'),
            'í' | 'ì' | 'î' | 'ï' => plain.push('i'),
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => plain.push('o'),
            'ú' | 'ù' | 'û' | 'ü' => plain.push('u'),
            'ç' => plain.push('c'),
            'ñ' => plain.push('n'),
            'ß' => plain.push_str("ss"),
            'أ' | 'إ' | 'آ' => plain.push('ا'),
            // Accents written as characters of their own, Arabic vowels, and what stretches or
            // breaks a word without being seen.
            '\u{300}'..='\u{36f}' | '\u{640}' | '\u{64b}'..='\u{652}' => {}
            '\u{ad}' | '\u{200b}'..='\u{200f}' => {}
            c => plain.push(c),
        }
    }
    plain
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty() && !BETWEEN.contains(word))
        .map(str::to_string)
        .collect()
}

/// Whether a label says that pressing it pays or orders.
fn says_it_pays(label: &str) -> bool {
    label.lines().any(|line| {
        let words = words(line);
        let together = |pair: &[String]| {
            let is = |list: &[&str], word: &String| list.contains(&word.as_str());
            TOGETHER.iter().any(|(done, to)| {
                (is(done, &pair[0]) && is(to, &pair[1])) || (is(to, &pair[0]) && is(done, &pair[1]))
            })
        };
        words.iter().any(|word| PAYS.contains(&word.as_str())) || words.windows(2).any(together)
    })
}

/// The script that says what `step` would press; `None` for a step that presses nothing.
pub(super) fn look(step: &Value) -> Option<String> {
    let (element, enter) = match step["click"].as_str() {
        Some(target) => (super::find_js(target), false),
        None if step["press"] == "Enter" => ("document.activeElement".to_string(), true),
        None => return None,
    };
    let look = LOOK.replace("SERVICES", &json!(SERVICES).to_string());
    Some(format!("{look}({element}, {enter})"))
}

/// Whether what [`look`]'s script `saw` is a payment.
pub(super) fn is_payment(saw: &Value) -> bool {
    let Some(saw) = saw.as_str() else {
        // Nothing is there to press, as the step itself will say.
        return false;
    };
    // An answer that this script does not give is no reason to go on.
    serde_json::from_str(saw).map_or(true, |(label, card): (String, bool)| {
        card || says_it_pays(&label)
    })
}

/// `script` of a step, run only while the page still shows what was seen: it may change between
/// the look and the step.
pub(super) fn unchanged(look: &str, saw: &Value, script: &str) -> String {
    format!(
        "(() => {{ if ({look} !== {saw}) throw new Error('the page changed before this step'); \
         return {script}; }})()"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_that_pays_is_known_in_every_language() {
        for label in [
            "Pay now",
            "PAY €20.00",
            "Buy it now",
            "Place your order",
            "Order now",
            "Complete purchase",
            "Pagar agora",
            "Finalizar a compra",
            "Confirmar encomenda",
            "Fazer uma doação",
            "Realizar pedido",
            "Confirmar el pago",
            "Payer 20 €",
            "Passer la commande",
            "Valider ma commande",
            "Régler la commande",
            "Faire un don",
            "Jetzt bezahlen",
            "Zahlungspflichtig bestellen",
            "Kauf abschließen",
            "Zahlung bestätigen",
            "Jetzt zahlen",
            "ادفع الآن",
            "إتمام الطلب",
            "تأكيد الدفع",
            "اطلب الآن",
            "Weiter\nPay with card",
        ] {
            assert!(says_it_pays(label), "{label}: {:?}", words(label));
        }
    }

    #[test]
    fn an_ordinary_label_is_pressed() {
        for label in [
            "",
            "Send",
            "Send message",
            "Continue",
            "Add to basket",
            "Order history",
            "Purchase history",
            "Payment methods",
            "Sort in ascending order",
            "Submit",
            "Enviar",
            "Enviar pedido",
            "Adicionar ao carrinho",
            "Ver encomendas",
            "Enviar mensaje",
            "Envoyer",
            "Voir mes commandes",
            "Absenden",
            "Nachricht senden",
            "Zahlen und Fakten",
            "إرسال",
            "إرسال الطلب",
            "Confirm\nOrder history",
        ] {
            assert!(!says_it_pays(label), "{label}: {:?}", words(label));
        }
    }

    #[test]
    fn only_a_click_and_enter_are_looked_at() {
        for step in [
            json!({ "type": "Pay", "into": "#q" }),
            json!({ "press": "Tab" }),
            json!({ "wait": 100 }),
            json!({ "goto": "https://example.com" }),
        ] {
            assert!(look(&step).is_none(), "{step}");
        }
        let click = look(&json!({ "click": "#buy" })).unwrap();
        assert!(
            click.contains("#buy") && click.contains("stripe.com") && click.ends_with("false)")
        );
        assert!(look(&json!({ "press": "Enter" })).is_some());
        // A card field stops whatever the button says; a step that finds nothing goes on to say so.
        assert!(is_payment(&json!(r#"["Continue",true]"#)));
        assert!(is_payment(&json!(r#"["Pay now",false]"#)));
        assert!(is_payment(&json!("done")));
        for other in [json!(r#"["Continue",false]"#), Value::Null] {
            assert!(!is_payment(&other));
        }
    }
}
