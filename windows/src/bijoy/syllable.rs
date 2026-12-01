//! One in-progress syllable: a port of `Sources/NuktaEngine/Syllable.swift`.

/// A key of the syllable, stored in the order the keys were pressed (Bijoy/visual order).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Token {
    Consonant(&'static str),
    Hasanta,
    ExplicitHasanta,
    Phala(&'static str),
    PreKar(&'static str),
    PostKar(&'static str),
    Reph,
    Sign(&'static str),
    Vowel(&'static str),
    /// ি ে ৈ pressed once after a consonant; not shown until the next key decides.
    WaitingKar(&'static str),
}

pub(crate) const HASANTA: &str = "\u{09CD}";

/// ি ে ৈ
pub(crate) fn is_pre_base_kar(kar: &str) -> bool {
    matches!(kar, "\u{09BF}" | "\u{09C7}" | "\u{09C8}")
}

/// `g` + kar → full vowel.
pub(crate) fn independent_vowel(kar: &'static str) -> &'static str {
    match kar {
        "\u{09BE}" => "আ", "\u{09BF}" => "ই", "\u{09C0}" => "ঈ", "\u{09C1}" => "উ", "\u{09C2}" => "ঊ",
        "\u{09C3}" => "ঋ", "\u{09C7}" => "এ", "\u{09C8}" => "ঐ", "\u{09CB}" => "ও", "\u{09D7}" => "ঔ",
        other => other,
    }
}

/// The keys of one syllable. `rendered` turns them into correct Unicode (logical) order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Syllable {
    pub(crate) tokens: Vec<Token>,
}

impl Syllable {
    pub(crate) fn is_empty(&self) -> bool {
        self.tokens.is_empty()
    }

    pub(crate) fn has_cluster(&self) -> bool {
        self.tokens.iter().any(|t| matches!(t, Token::Consonant(_)))
    }

    pub(crate) fn has_reph(&self) -> bool {
        self.tokens.contains(&Token::Reph)
    }

    pub(crate) fn has_pre_kar(&self) -> bool {
        self.tokens.iter().any(|t| matches!(t, Token::PreKar(_)))
    }

    pub(crate) fn last_is_hasanta(&self) -> bool {
        self.tokens.last() == Some(&Token::Hasanta)
    }

    /// A kar or sign after the consonants closes the cluster: no more consonants can join.
    /// (A pre-base kar typed first, classic style, doesn't.)
    pub(crate) fn is_cluster_closed(&self) -> bool {
        self.tokens.iter().enumerate().any(|(index, token)| match token {
            Token::PostKar(_) | Token::Sign(_) | Token::ExplicitHasanta => true,
            Token::PreKar(_) => index > 0,
            _ => false,
        })
    }

    /// A phala can still join the consonant: after a kar too (ট + ু + ্য = ট্যু, typed either way),
    /// but not after ং ঃ ঁ or a visible hasanta, which end the syllable.
    pub(crate) fn accepts_phala(&self) -> bool {
        self.has_cluster() && !self.tokens.iter().any(|t| matches!(t, Token::Sign(_) | Token::ExplicitHasanta))
    }

    pub(crate) fn push(&mut self, token: Token) {
        self.tokens.push(token);
    }

    pub(crate) fn pop(&mut self) {
        self.tokens.pop();
    }

    /// What is on screen while the syllable is being typed: everything, a trailing ্ included
    /// (m g → ম্, so it is clear the next consonant joins it).
    pub(crate) fn visible_rendered(&self) -> String {
        if !self.has_cluster() {
            // অ (Shift+F) shows straight away; an f after it still turns it into আ.
            if matches!(self.tokens.first(), Some(Token::Vowel(_))) {
                return self.rendered();
            }
            // So does a ি ে ৈ typed before its consonant (c j → কে): ে now, কে with the j.
            // It sits on a no-break space, so it neither clings to the letter before it (হে + ে
            // showed as হেে) nor gets a dotted circle. The space is only shown, never typed.
            // Whatever follows it before the consonant shows too (c f → ো, c Q → েং).
            // macOS does the same (the kar as marked text); Python still holds it back.
            //
            // A ্ with no letter to sit on (g f → আ, g first) shows the same way. A key that changes
            // nothing on screen is one some apps take as unused, and type themselves: users got
            // "gআমার" for g f m v.
            if matches!(self.tokens.first(), Some(Token::PreKar(_) | Token::Hasanta)) {
                return format!("\u{00A0}{}", self.rendered());
            }
            return String::new();
        }
        if self.last_is_hasanta() && self.has_pre_kar() {
            // A ি ে ৈ typed ahead (c j g, on the way to ক্তে) can't sit after the ্: ক্ে would
            // show broken, with a dotted circle. Until the next consonant it stays apart, on its
            // no-break space, ahead of the ক্: in the order it was typed.
            let mut kars = String::new();
            let mut rest = Syllable::default();
            for token in &self.tokens {
                match token {
                    Token::PreKar(k) => kars.push_str(k),
                    other => rest.push(other.clone()),
                }
            }
            return format!("\u{00A0}{kars}{}", rest.rendered());
        }
        match self.tokens.last() {
            // A ি ে ৈ pressed once after a consonant (i c in হরেক, হয়ে) most often waits for the
            // next one: shown apart, on a no-break space, like one typed first. Pressed again
            // it joins this consonant (j c c → কে).
            Some(Token::WaitingKar(kar)) => {
                let mut without_kar = self.clone();
                without_kar.pop();
                format!("{}\u{00A0}{kar}", without_kar.rendered())
            }
            _ => self.rendered(),
        }
    }

    pub(crate) fn rendered(&self) -> String {
        let mut cluster = String::new();
        let mut pre = String::new();
        let mut post: Vec<&str> = Vec::new();
        let mut signs = String::new();
        let mut reph = false;

        for token in &self.tokens {
            match token {
                Token::Consonant(c) => cluster.push_str(c),
                Token::Hasanta => cluster.push_str(HASANTA),
                Token::ExplicitHasanta => {
                    cluster.push_str(HASANTA);
                    cluster.push('\u{200C}');
                }
                Token::Phala(p) => {
                    // র + ্য needs a ZWJ so it renders as র‍্য (র‍্যাব), not as reph + য.
                    if *p == "\u{09CD}য" && cluster.ends_with('র') {
                        cluster.push('\u{200D}');
                    }
                    cluster.push_str(p);
                }
                Token::PreKar(k) => pre.push_str(k),
                Token::PostKar(k) => post.push(k),
                Token::Reph => reph = true,
                Token::Sign(s) => signs.push_str(s),
                Token::Vowel(v) => cluster.push_str(v),
                Token::WaitingKar(_) => {}
            }
        }

        // Split vowels: ে … া → ো, ে … ৗ → ৌ, ে … ো → ো; ৗ on its own after a consonant → ৌ (j X → কৌ)
        if pre == "\u{09C7}" && !post.is_empty() {
            let first = post[0];
            if first == "\u{09BE}" || first == "\u{09CB}" {
                pre = "\u{09CB}".into();
                post.remove(0);
            } else if first == "\u{09D7}" {
                pre = "\u{09CC}".into();
                post.remove(0);
            }
        } else if pre.is_empty() && !cluster.is_empty() && post.first() == Some(&"\u{09D7}") {
            post[0] = "\u{09CC}";
        }

        // A ্ left at the end of the cluster, with a kar or ং ঃ ঁ after it (c j g Q, j g A f):
        // nothing can follow ্ there, so it was pressed by mistake and is left out (কেং, র্কা),
        // rather than typing ক্েং with a dotted circle. A ্ that ends the syllable (ক্) stays.
        if cluster.ends_with(HASANTA) && !(pre.is_empty() && post.is_empty() && signs.is_empty()) {
            cluster.truncate(cluster.len() - HASANTA.len());
        }

        let mut out = String::new();
        if reph {
            out.push('র');
            out.push_str(HASANTA);
        }
        out.push_str(&cluster);
        out.push_str(&pre);
        for k in post {
            out.push_str(k);
        }
        out.push_str(&signs);
        out
    }
}
