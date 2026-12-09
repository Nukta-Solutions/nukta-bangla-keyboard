/// One in-progress syllable, stored in the order the keys were pressed (Bijoy/visual order).
/// `rendered` turns it into correct Unicode (logical) order.
struct Syllable: Equatable {
    enum Token: Equatable {
        case consonant(String)
        case hasanta
        case explicitHasanta
        case phala(String)
        case preKar(String)
        case postKar(String)
        case reph
        case sign(String)
        case vowel(String)
        /// ি ে ৈ pressed once after a consonant: shown apart until the next key decides.
        case waitingKar(String)
    }

    static let hasantaChar = "\u{09CD}"
    static let preBaseKars: Set<String> = ["\u{09BF}", "\u{09C7}", "\u{09C8}"] // ি ে ৈ

    /// `g` + kar → full vowel.
    static let independentVowels: [String: String] = [
        "\u{09BE}": "আ", "\u{09BF}": "ই", "\u{09C0}": "ঈ", "\u{09C1}": "উ", "\u{09C2}": "ঊ",
        "\u{09C3}": "ঋ", "\u{09C7}": "এ", "\u{09C8}": "ঐ", "\u{09CB}": "ও", "\u{09D7}": "ঔ",
    ]

    private(set) var tokens: [Token] = []

    var isEmpty: Bool { tokens.isEmpty }
    var hasCluster: Bool { tokens.contains { if case .consonant = $0 { return true }; return false } }
    var hasReph: Bool { tokens.contains(.reph) }
    var hasPreKar: Bool { tokens.contains { if case .preKar = $0 { return true }; return false } }
    var lastIsHasanta: Bool { tokens.last == .hasanta }
    /// A kar or sign after the consonants closes the cluster: no more consonants can join.
    /// (A pre-base kar typed first, classic style, doesn't.)
    var isClusterClosed: Bool {
        tokens.enumerated().contains { index, token in
            switch token {
            case .postKar, .sign, .explicitHasanta: return true
            case .preKar: return index > 0
            default: return false
            }
        }
    }

    /// A phala can still join the consonant: after a kar too (ট + ু + ্য = ট্যু, typed either way),
    /// but not after ং ঃ ঁ or a visible hasanta, which end the syllable.
    var acceptsPhala: Bool {
        hasCluster && !tokens.contains { token in
            switch token {
            case .sign, .explicitHasanta: return true
            default: return false
            }
        }
    }

    static func isWaitingKar(_ token: Token) -> Bool {
        if case .waitingKar = token { return true }
        return false
    }

    mutating func append(_ token: Token) { tokens.append(token) }
    mutating func removeLast() { tokens.removeLast() }

    /// Begun with a ি ে ৈ typed before its consonant, which hasn't come yet (c → ে, waiting for
    /// the j of কে; c f → ো, c Q → েং).
    var isKarAhead: Bool {
        guard !hasCluster, case .preKar = tokens.first else { return false }
        return true
    }

    /// A ি ে ৈ typed ahead, then its consonant and ্ (c j g, on the way to ক্তে): the kar can't
    /// sit after the ্ (ক্ে shows broken, with a dotted circle), so until the next consonant it
    /// shows apart, ahead of the ক্.
    var isKarAheadOfLink: Bool {
        lastIsHasanta && hasPreKar
    }

    /// `visibleRendered` holds a ি ে ৈ (or a lone ্) on a no-break space, from the space to the
    /// end: typed ahead of its consonant, pressed once after one, or ahead of a ্. The next key
    /// decides where it goes. The macOS writer keeps it marked, out of the document.
    var showsKarApart: Bool {
        isKarAhead || isKarAheadOfLink || isLoneHasanta || tokens.last.map(Self.isWaitingKar) == true
    }

    /// A ্ with no letter of its own (g first, on the way to g f → আ).
    var isLoneHasanta: Bool {
        !hasCluster && tokens.first == .hasanta
    }

    /// What is on screen while the syllable is being typed: everything, a trailing ্ included
    /// (m g → ম্, so it is clear the next consonant joins it). Without a consonant, অ shows, and a
    /// ি ে ৈ typed ahead or a lone ্ shows on a no-break space.
    var visibleRendered: String {
        guard hasCluster else {
            // অ (Shift+F) shows straight away; an f after it still turns it into আ.
            if case .vowel = tokens.first { return rendered }
            // So does a ি ে ৈ typed before its consonant (c j → কে): ে now, কে with the j. It
            // sits on a no-break space, so it neither clings to the letter before it (হে + ে
            // showing as হেে) nor gets a dotted circle. The space is only shown, never typed.
            // Whatever follows it before the consonant shows too (c f → ো, c Q → েং).
            if isKarAhead { return "\u{00A0}" + rendered }
            // A lone ্ (g first) shows the same way: a key that changes nothing on screen is one
            // some apps type themselves (users got "gআমার" for g f m v).
            if isLoneHasanta { return "\u{00A0}" + rendered }
            return ""
        }
        if isKarAheadOfLink {
            var kars = ""
            var rest = Syllable()
            for token in tokens {
                if case .preKar(let k) = token { kars += k } else { rest.append(token) }
            }
            return "\u{00A0}" + kars + rest.rendered
        }
        // A ি ে ৈ pressed once after a consonant (c after র in হরেক) most often waits for the
        // next one: shown apart, on a no-break space, like one typed first. Pressed again it
        // joins this consonant (j c c → কে).
        if case .waitingKar(let k) = tokens.last {
            var withoutKar = self
            withoutKar.removeLast()
            return withoutKar.rendered + "\u{00A0}" + k
        }
        return rendered
    }

    var rendered: String {
        var cluster = ""
        var pre = ""
        var post: [String] = []
        var signs = ""
        var reph = false

        for token in tokens {
            switch token {
            case .consonant(let c): cluster += c
            case .hasanta: cluster += Self.hasantaChar
            case .explicitHasanta: cluster += Self.hasantaChar + "\u{200C}"
            case .phala(let p):
                // র + ্য needs a ZWJ so it renders as র‍্য (র‍্যাব), not as reph + য.
                if p == Self.hasantaChar + "য", cluster.unicodeScalars.last == "র" {
                    cluster += "\u{200D}"
                }
                cluster += p
            case .preKar(let k): pre += k
            case .postKar(let k): post.append(k)
            case .reph: reph = true
            case .sign(let s): signs += s
            case .vowel(let v): cluster += v
            case .waitingKar: break
            }
        }

        // Split vowels: ে … া → ো, ে … ৗ → ৌ, ে … ো → ো; ৗ on its own after a consonant → ৌ (j X → কৌ)
        if pre == "\u{09C7}", let first = post.first {
            if first == "\u{09BE}" || first == "\u{09CB}" { pre = "\u{09CB}"; post.removeFirst() }
            else if first == "\u{09D7}" { pre = "\u{09CC}"; post.removeFirst() }
        } else if pre.isEmpty, !cluster.isEmpty, post.first == "\u{09D7}" {
            post[0] = "\u{09CC}"
        }

        // A ্ left at the end of the cluster, with a kar or ং ঃ ঁ after it (c j g Q, j g A f):
        // nothing can follow ্ there, so it was pressed by mistake and is left out (কেং, র্কা),
        // rather than typing ক্েং with a dotted circle. A ্ that ends the syllable (ক্) stays.
        // (Scalars, not hasSuffix: ক্ is one Character, so a String suffix check never sees the ্.)
        if cluster.unicodeScalars.last == "\u{09CD}", !(pre.isEmpty && post.isEmpty && signs.isEmpty) {
            cluster.unicodeScalars.removeLast()
        }

        return (reph ? "র" + Self.hasantaChar : "") + cluster + pre + post.joined() + signs
    }
}
