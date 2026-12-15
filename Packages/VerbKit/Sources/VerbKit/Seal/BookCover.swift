import Foundation

/// One face of the Kotobako cover, as 0xRRGGBB colours: the cloth, the spine crease, the
/// binding holes and thread, and the title slip with its genkō grid, kana ink and mark.
public struct BookCoverColors: Equatable, Sendable {
    public let cover: UInt32, crease: UInt32, hole: UInt32
    public let thread: UInt32
    public let slip: UInt32, grid: UInt32, ink: UInt32
    public let mark: UInt32
}

/// The Kotobako "Book of words" cover (brand canvas, Round 3, I): a stitch-bound book with a
/// vertical title slip holding こ と ば こ in genkō squares. It is the app icon, the alternate icons,
/// the Mac icon and the launch screen. `make icons` compiles this file into the icon generator, and
/// App's `CoverView` draws the launch screen from it, so both read the same numbers.
///
/// Everything is laid out in a 100-unit box, y down. Colours belong to the themes: five are chosen
/// per theme half and the crease, hole and grid are mixed from them.
public enum BookCover {
    // MARK: Layout (100-unit box, y down)

    /// The spine crease, a hairline where the cover folds.
    public static let creaseX = 27.0, creaseWidth = 0.7
    /// Four-hole binding: the thread runs down through the holes and out over the spine.
    public static let holeX = 12.0, holes: [Double] = [20, 40, 60, 80]
    public static let threadWidth = 1.5, holeRadius = 1.5
    /// The title slip: x, y, width, height.
    public static let slip = (x: 49.0, y: 9.0, width: 27.0, height: 82.0)
    /// The four genkō squares, centred in the slip.
    public static let cell = 19.0, gridWidth = 0.8
    public static let kana = "ことばこ", em = 14.5
    /// Shippori Mincho's ideographic em box runs from −0.12 to 0.88 em, so its centre is 0.38 em
    /// above the baseline: each kana's em box is centred in its square, as on manuscript paper.
    public static let emCentre = 0.38
    /// The mark: a dot tucked into the last square's lower right corner.
    public static let markInset = 2.7, markRadius = 1.6
    /// iOS's icon mask, as a plain rounded-rect radius relative to the side, for the launch
    /// screen's cover (where nothing else rounds it).
    public static let cornerRadius = 0.2237

    /// The top-left corner of the first genkō square.
    public static var gridOrigin: (x: Double, y: Double) {
        (slip.x + (slip.width - cell) / 2, slip.y + (slip.height - 4 * cell) / 2)
    }

    /// The centre of square `index` (0…3), top to bottom.
    public static func cellCentre(_ index: Int) -> (x: Double, y: Double) {
        let o = gridOrigin
        return (o.x + cell / 2, o.y + Double(index) * cell + cell / 2)
    }

    /// The mark's centre.
    public static var markCentre: (x: Double, y: Double) {
        let o = gridOrigin
        return (o.x + cell - markInset, o.y + 4 * cell - markInset)
    }

    // MARK: Colours

    /// Mixes two 0xRRGGBB colours: `t` = 0 is `a`, 1 is `b`.
    public static func mix(_ a: UInt32, _ b: UInt32, _ t: Double) -> UInt32 {
        func channel(_ shift: UInt32) -> UInt32 {
            let x = Double((a >> shift) & 255), y = Double((b >> shift) & 255)
            return UInt32((x * (1 - t) + y * t).rounded()) << shift
        }
        return channel(16) | channel(8) | channel(0)
    }

    /// A day face: the cloth `cover`, the binding `thread`, the slip in the theme's `paper`, the
    /// kana in its `ink`, and its `mark` colour after the last kana.
    static func day(cover: UInt32, thread: UInt32, paper: UInt32, ink: UInt32, mark: UInt32) -> BookCoverColors {
        BookCoverColors(
            cover: cover, crease: mix(cover, 0x000000, 0.18), hole: mix(cover, 0x000000, 0.35),
            thread: thread,
            slip: paper, grid: mix(mark, paper, 0.55), ink: ink,
            mark: mark
        )
    }

    /// The same book at night: the day cloth sunk into the dark half's paper, a dimmer thread,
    /// the slip in the dark half's ink with the kana in its paper, and the dark half's mark.
    static func night(day: UInt32, paper: UInt32, thread: UInt32, slip: UInt32, mark: UInt32) -> BookCoverColors {
        let cloth = mix(day, paper, 0.72)
        return BookCoverColors(
            cover: cloth, crease: mix(cloth, 0x000000, 0.3), hole: mix(cloth, 0x000000, 0.4),
            thread: thread,
            slip: slip, grid: mix(mark, slip, 0.5), ink: paper,
            mark: mark
        )
    }

    /// The tinted face iOS recolours from luminance: a black cover, a grey thread, a light slip
    /// with black kana and a mid-grey grid and mark. The same for every theme.
    public static let tinted = BookCoverColors(
        cover: 0x000000, crease: 0x141414, hole: 0x000000,
        thread: 0x5A5A5A,
        slip: 0xE6E6E6, grid: 0x8C8C8C, ink: 0x000000,
        mark: 0x7A7A7A
    )

    /// A theme half's cover. Slip paper, ink and mark are that half's palette tokens (App's
    /// ThemePalettes); the cloth and thread are chosen per theme.
    public static func colors(for theme: ThemeID, isDark: Bool) -> BookCoverColors {
        switch (theme, isDark) {
        case (.light, false): day(cover: 0x2B3A5C, thread: 0xC9B98F, paper: 0xF2EDE2, ink: 0x1E2633, mark: 0xC2372B)
        case (.light, true): night(day: 0x2B3A5C, paper: 0x14171C, thread: 0x8C8266, slip: 0xE9E3D3, mark: 0xEF6B5E)
        case (.pastel, false): day(cover: 0x8C78C9, thread: 0xF6C9DA, paper: 0xFBF5FA, ink: 0x3A2E4A, mark: 0xC43A5C)
        case (.pastel, true): night(day: 0x8C78C9, paper: 0x1C1724, thread: 0x8E7BB8, slip: 0xF0E8F6, mark: 0xF27A98)
        case (.sand, false): day(cover: 0x9A7448, thread: 0xEFE4CF, paper: 0xF2EBDF, ink: 0x3B2F22, mark: 0xB5432A)
        case (.sand, true): night(day: 0x9A7448, paper: 0x1E1A15, thread: 0x9A8566, slip: 0xF1E8DA, mark: 0xE8775A)
        case (.matcha, false): day(cover: 0x4A6B35, thread: 0xDCCF98, paper: 0xEEF1E6, ink: 0x24361F, mark: 0xB23A2E)
        case (.matcha, true): night(day: 0x4A6B35, paper: 0x141A12, thread: 0x8A9A66, slip: 0xE6EDDC, mark: 0xEC7A66)
        case (.latte, false): day(cover: 0x8A5A3C, thread: 0xEBD9C3, paper: 0xF5EEE6, ink: 0x4A3426, mark: 0xB5442F)
        case (.latte, true): night(day: 0x8A5A3C, paper: 0x1F1712, thread: 0xA0805F, slip: 0xF0E6DC, mark: 0xF07A62)
        case (.iceCream, false): day(cover: 0xE07AA0, thread: 0xFFF0F4, paper: 0xFFF6F8, ink: 0x3D2B3A, mark: 0xC7365E)
        case (.iceCream, true): night(day: 0xE07AA0, paper: 0x1F1720, thread: 0xB07A92, slip: 0xF6E6EE, mark: 0xFF7A9A)
        case (.northernLights, false): day(cover: 0x12283A, thread: 0x5FE3B0, paper: 0xEEF5F6, ink: 0x12283A, mark: 0xC2364A)
        case (.northernLights, true): night(day: 0x12283A, paper: 0x0D1622, thread: 0x3FA684, slip: 0xE6F1F2, mark: 0xFF7A8A)
        case (.nocturnal, false): day(cover: 0x3D3680, thread: 0xB9B3FF, paper: 0xF3F2FA, ink: 0x24223F, mark: 0xBF3F30)
        case (.nocturnal, true): night(day: 0x3D3680, paper: 0x0B0B14, thread: 0x6F68C0, slip: 0xD9D7F0, mark: 0xE8836F)
        case (.halloween, false): day(cover: 0xD9661A, thread: 0x2E2135, paper: 0xF6EFE4, ink: 0x2E2135, mark: 0x4D7A2A)
        case (.halloween, true): night(day: 0xD9661A, paper: 0x17121C, thread: 0x6E8F44, slip: 0xF5EBDD, mark: 0xFF8A2A)
        case (.christmas, false): day(cover: 0x1F6B45, thread: 0xD9B45A, paper: 0xF4F0E8, ink: 0x163A2A, mark: 0xB3202C)
        case (.christmas, true): night(day: 0x1F6B45, paper: 0x0F1D16, thread: 0xB39752, slip: 0xF1ECE0, mark: 0xEF6B5E)
        }
    }
}
