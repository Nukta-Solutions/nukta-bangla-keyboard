import Cocoa

/// বিজয় লেআউট and ফোনেটিক গাইড: two read-only windows that show how to type, opened by the button
/// under the layout picker in the settings (বিজয় লেআউট দেখুন with বিজয় picked, ফোনেটিক গাইড দেখুন
/// with ফোনেটিক). The design is the two modals in windows/design/settings-preview.html.
///
/// The same content as windows/src/bin/settings/guide.rs and linux/nukta_bangla/guide_dialog.py:
/// keep the three in step. The keyboard is KeyMap.swift drawn out; the phonetic examples were
/// checked against riti's own parser (okkhor): korrm → কর্ম, .` → a full stop, k,, → ক্‌.
final class GuideWindow: NSObject, NSWindowDelegate {
    enum Kind { case bijoy, phonetic }

    static let bijoy = GuideWindow(.bijoy)
    static let phonetic = GuideWindow(.phonetic)

    private let kind: Kind
    private var window: NSWindow?

    private init(_ kind: Kind) {
        self.kind = kind
    }

    func show() {
        if window == nil {
            let view = GuideView(kind)
            let window = DarkWindow(contentRect: NSRect(origin: .zero, size: view.frame.size),
                                    styleMask: [.titled, .closable], backing: .buffered, defer: false)
            window.title = kind == .bijoy ? "নুকতা বাংলা — বিজয় লেআউট" : "নুকতা বাংলা — ফোনেটিক গাইড"
            Theme.style(window)
            window.contentView = view
            window.delegate = self
            window.center()
            self.window = window
        }
        NSApp.activate(ignoringOtherApps: true)
        window?.makeKeyAndOrderFront(nil)
        window?.orderFrontRegardless()
    }

    func windowWillClose(_ notification: Notification) {
        window = nil
    }
}

/// The content, drawn: the title, the keyboard or the letter chips, and the rules.
private final class GuideView: NSView {
    private let kind: GuideWindow.Kind

    private static let pad: CGFloat = 24
    private static let keyWidth: CGFloat = 46
    private static let keyHeight: CGFloat = 50
    private static let keyGap: CGFloat = 5

    /// A key: the letter on it, what it types alone, and with Shift. A kar or sign sits on a
    /// no-break space, so it isn't drawn on a dotted circle. A width over 0 is a wide key (Tab,
    /// Shift…) that types nothing; it shares what the ordinary keys leave.
    private typealias Key = (label: String, alone: String, shifted: String, wide: CGFloat)

    private static let rows: [[Key]] = [
        [("`", "", "", 0), ("1", "১", "", 0), ("2", "২", "", 0), ("3", "৩", "", 0), ("4", "৪", "৳", 0),
         ("5", "৫", "", 0), ("6", "৬", "", 0), ("7", "৭", "\u{A0}ঁ", 0), ("8", "৮", "", 0), ("9", "৯", "", 0),
         ("0", "০", "", 0), ("-", "", "", 0), ("=", "", "", 0), ("Delete", "", "", 1)],
        [("Tab", "", "", 1), ("Q", "ঙ", "\u{A0}ং", 0), ("W", "য", "য়", 0), ("E", "ড", "ঢ", 0), ("R", "প", "ফ", 0),
         ("T", "ট", "ঠ", 0), ("Y", "চ", "ছ", 0), ("U", "জ", "ঝ", 0), ("I", "হ", "ঞ", 0), ("O", "গ", "ঘ", 0),
         ("P", "ড়", "ঢ়", 0), ("[", "", "", 0), ("]", "", "", 0), ("\\", "ৎ", "\u{A0}ঃ", 0)],
        [("Caps", "", "", 1), ("A", "\u{A0}ৃ", "র্", 0), ("S", "\u{A0}ু", "\u{A0}ূ", 0), ("D", "\u{A0}ি", "\u{A0}ী", 0),
         ("F", "\u{A0}া", "অ", 0), ("G", "\u{A0}্", "।", 0), ("H", "ব", "ভ", 0), ("J", "ক", "খ", 0), ("K", "ত", "থ", 0),
         ("L", "দ", "ধ", 0), (";", "", "", 0), ("'", "", "", 0), ("Return", "", "", 1)],
        [("Shift", "", "", 1), ("Z", "\u{A0}্র", "\u{A0}্য", 0), ("X", "\u{A0}ো", "\u{A0}ৌ", 0), ("C", "\u{A0}ে", "\u{A0}ৈ", 0),
         ("V", "র", "ল", 0), ("B", "ন", "ণ", 0), ("N", "স", "ষ", 0), ("M", "ম", "শ", 0), (",", "", "", 0), (".", "", "", 0),
         ("/", "", "", 0), ("Shift", "", "", 1)],
    ]

    private static let bijoyRules: [(String, String)] = [
        ("কার আগে:", "c j → কে,  d j → কি"),
        ("যুক্তাক্ষর:", "মাঝে g দিন, j g k → ক্ত"),
        ("স্বরবর্ণ:", "g তারপর কার, g f → আ, g d → ই"),
        ("রেফ:", "অক্ষরের পরে A, j A → র্ক"),
        ("য-ফলা, র-ফলা:", "j Z → ক্য, j z → ক্র"),
        ("হসন্ত দেখাতে:", "g দুবার, j g g → ক্‌"),
    ]

    private static let vowels: [(String, String)] = [
        ("o", "অ"), ("a", "আ\u{A0}া"), ("i", "ই\u{A0}ি"), ("I", "ঈ\u{A0}ী"), ("u", "উ\u{A0}ু"), ("U", "ঊ\u{A0}ূ"),
        ("rri", "ঋ\u{A0}ৃ"), ("e", "এ\u{A0}ে"), ("OI", "ঐ\u{A0}ৈ"), ("O", "ও\u{A0}ো"), ("OU", "ঔ\u{A0}ৌ"),
    ]

    private static let consonants: [(String, String)] = [
        ("kh", "খ"), ("gh", "ঘ"), ("Ng", "ঙ"), ("c", "চ"), ("ch", "ছ"), ("jh", "ঝ"),
        ("NG", "ঞ"), ("T", "ট"), ("Th", "ঠ"), ("D", "ড"), ("Dh", "ঢ"), ("N", "ণ"),
        ("th", "থ"), ("dh", "ধ"), ("f", "ফ"), ("v", "ভ"), ("z", "য"), ("sh", "শ"),
        ("Sh", "ষ"), ("R", "ড়"), ("y", "য়"), ("t``", "ৎ"), ("ng", "\u{A0}ং"), ("^", "\u{A0}ঁ"),
    ]

    private static let phoneticRules: [(String, String)] = [
        ("যুক্তাক্ষর নিজেই হয়:", "kt → ক্ত, shikkha → শিক্ষা"),
        ("রেফ:", "rr, korrm → কর্ম"),
        ("য-ফলা, ব-ফলা:", "kya → ক্যা, sw → স্ব"),
        ("র-ফলা, ঋ-কার:", "kr → ক্র, krri → কৃ"),
        ("দাঁড়ি:", ". → ।, ইংরেজি ডট .`"),
        ("হসন্ত দেখাতে:", ",, দিন, k,, → ক্‌"),
    ]

    init(_ kind: GuideWindow.Kind) {
        self.kind = kind
        super.init(frame: .zero)
        // A measuring pass finds the height.
        setFrameSize(NSSize(width: kind == .bijoy ? 812 : 640, height: arrange(drawing: false)))
    }

    required init?(coder: NSCoder) { nil }

    override var isFlipped: Bool { true }

    override func draw(_ dirtyRect: NSRect) {
        Theme.background.setFill()
        bounds.fill()
        _ = arrange(drawing: true)
    }

    // MARK: Layout, drawing when asked

    private var drawing = false

    /// Lays the content out from the top; draws it when `drawing`. Returns the height used.
    private func arrange(drawing: Bool) -> CGFloat {
        self.drawing = drawing
        let width = frame.width > 0 ? frame.width : (kind == .bijoy ? 812 : 640)
        switch kind {
        case .bijoy:
            var y = head("বিজয় লেআউট", "কোন বোতামে কোন অক্ষর। Shift চেপে ধরলে বোতামের ওপরের কোণের অক্ষরটা আসে।", width: width)
            y = keyboard(y: y, width: width) + 10
            text("বড় অক্ষর: শুধু বোতাম", NSRect(x: Self.pad, y: y, width: 160, height: 18), Fonts.ui(12), Theme.dim)
            text("কমলা: Shift + বোতাম", NSRect(x: Self.pad + 170, y: y, width: 200, height: 18), Fonts.ui(12), Theme.orange)
            y += 18 + 12
            return rules(Self.bijoyRules, y: y, width: width) + 18
        case .phonetic:
            var y = head("ফোনেটিক গাইড", "উচ্চারণ যেমন, ইংরেজি অক্ষরে তেমন লিখুন: ami → আমি, bangla → বাংলা। বানান মনে না পড়লে তালিকা থেকে ঠিক শব্দটা বেছে নিন।",
                         width: width)
            y = pairs("স্বরবর্ণ আর কার", Self.vowels, y: y, width: width)
            y = pairs("যেসব বর্ণ একটু আলাদা (বড় হাতের অক্ষরে অন্য বর্ণ: t → ত, T → ট)", Self.consonants, y: y + 6, width: width)
            return rules(Self.phoneticRules, y: y + 12, width: width) + 18
        }
    }

    /// The title and the line under it; the y below them.
    private func head(_ title: String, _ lead: String, width: CGFloat) -> CGFloat {
        let inner = width - 2 * Self.pad
        text(title, NSRect(x: Self.pad, y: 18, width: inner, height: 28), Fonts.ui(18, weight: .bold), Theme.ink)
        let height = textHeight(lead, Fonts.ui(12.5), width: inner)
        text(lead, NSRect(x: Self.pad, y: 48, width: inner, height: height), Fonts.ui(12.5), Theme.dim, wrap: true)
        return 48 + height + 14
    }

    private func keyboard(y: CGFloat, width: CGFloat) -> CGFloat {
        let inner = width - 2 * Self.pad
        let height = 4 * Self.keyHeight + 3 * Self.keyGap + 20
        rounded(NSRect(x: Self.pad, y: y, width: inner, height: height), radius: 10, fill: Theme.card, border: Theme.border)
        let rowWidth = inner - 20
        for (index, row) in Self.rows.enumerated() {
            let top = y + 10 + CGFloat(index) * (Self.keyHeight + Self.keyGap)
            let ordinary = CGFloat(row.filter { $0.wide == 0 }.count)
            let wideTotal = row.reduce(CGFloat(0)) { $0 + $1.wide }
            let gaps = CGFloat(row.count - 1) * Self.keyGap
            let wideUnit = wideTotal > 0 ? (rowWidth - gaps - ordinary * Self.keyWidth) / wideTotal : 0
            var x = Self.pad + 10
            for key in row {
                let keyWidth = key.wide > 0 ? key.wide * wideUnit : Self.keyWidth
                let rect = NSRect(x: x, y: top, width: keyWidth, height: Self.keyHeight)
                let off = key.wide == 0 && key.alone.isEmpty
                rounded(rect, radius: 6, fill: off ? Theme.box.withAlphaComponent(0.45) : Theme.box, border: Theme.border)
                if key.wide > 0 {
                    text(key.label, NSRect(x: x + 10, y: top + 16, width: keyWidth - 12, height: 18), Fonts.ui(11.5), Theme.faint)
                } else {
                    text(key.label, NSRect(x: x + 5, y: top + 3, width: 20, height: 15), Fonts.ui(10.5), Theme.faint)
                    if !key.shifted.isEmpty {
                        text(key.shifted, NSRect(x: x + 4, y: top + 1, width: keyWidth - 9, height: 18), Fonts.ui(13),
                             Theme.orange, alignment: .right)
                    }
                    if !key.alone.isEmpty {
                        text(key.alone, NSRect(x: x, y: top + 18, width: keyWidth, height: 28), Fonts.ui(19), Theme.ink,
                             alignment: .center)
                    }
                }
                x += keyWidth + Self.keyGap
            }
        }
        return y + height
    }

    /// A heading and a grid of roman → Bangla chips, six to a row; the y below them.
    private func pairs(_ heading: String, _ list: [(String, String)], y: CGFloat, width: CGFloat) -> CGFloat {
        text(heading, NSRect(x: Self.pad, y: y, width: width - 2 * Self.pad, height: 18), Fonts.ui(12, weight: .semibold),
             Theme.orange)
        let top = y + 22
        let gap: CGFloat = 5
        let chip = (width - 2 * Self.pad - 5 * gap) / 6
        let height: CGFloat = 30
        for (index, (roman, bangla)) in list.enumerated() {
            let x = Self.pad + CGFloat(index % 6) * (chip + gap)
            let rowTop = top + CGFloat(index / 6) * (height + gap)
            rounded(NSRect(x: x, y: rowTop, width: chip, height: height), radius: 6, fill: Theme.box, border: Theme.border)
            text(roman, NSRect(x: x + 8, y: rowTop + 7, width: chip / 2, height: 18),
                 .monospacedSystemFont(ofSize: 12, weight: .regular), Theme.dim)
            text(bangla, NSRect(x: x, y: rowTop + 4, width: chip - 8, height: 22), Fonts.ui(15), Theme.ink, alignment: .right)
        }
        let rowCount = CGFloat((list.count + 5) / 6)
        return top + rowCount * (height + gap) - gap + 10
    }

    /// Rules in two columns, a bold name before each; the y below them.
    private func rules(_ rules: [(String, String)], y: CGFloat, width: CGFloat) -> CGFloat {
        let column = (width - 2 * Self.pad - 22) / 2
        let line: CGFloat = 24
        for (index, (name, example)) in rules.enumerated() {
            let x = Self.pad + CGFloat(index % 2) * (column + 22)
            let top = y + CGFloat(index / 2) * line
            let bold = Fonts.ui(13, weight: .semibold)
            let nameWidth = (name as NSString).size(withAttributes: [.font: bold]).width + 6
            text(name, NSRect(x: x, y: top + 3, width: nameWidth, height: 20), bold, Theme.ink)
            text(example, NSRect(x: x + nameWidth, y: top + 3, width: column - nameWidth, height: 20), Fonts.ui(13), Theme.dim)
        }
        return y + CGFloat((rules.count + 1) / 2) * line
    }

    // MARK: Drawing helpers (no-ops in the measuring pass)

    private func text(_ string: String, _ rect: NSRect, _ font: NSFont, _ color: NSColor,
                      alignment: NSTextAlignment = .left, wrap: Bool = false) {
        guard drawing else { return }
        let paragraph = NSMutableParagraphStyle()
        paragraph.alignment = alignment
        paragraph.lineBreakMode = wrap ? .byWordWrapping : .byClipping
        (string as NSString).draw(with: rect, options: wrap ? [.usesLineFragmentOrigin] : [.usesLineFragmentOrigin, .truncatesLastVisibleLine],
                                  attributes: [.font: font, .foregroundColor: color, .paragraphStyle: paragraph])
    }

    private func textHeight(_ string: String, _ font: NSFont, width: CGFloat) -> CGFloat {
        let rect = (string as NSString).boundingRect(with: NSSize(width: width, height: 1000), options: [.usesLineFragmentOrigin],
                                                     attributes: [.font: font])
        return ceil(rect.height)
    }

    private func rounded(_ rect: NSRect, radius: CGFloat, fill: NSColor, border: NSColor) {
        guard drawing else { return }
        let path = NSBezierPath(roundedRect: rect.insetBy(dx: 0.5, dy: 0.5), xRadius: radius, yRadius: radius)
        fill.setFill()
        path.fill()
        border.setStroke()
        path.lineWidth = 1
        path.stroke()
    }
}
