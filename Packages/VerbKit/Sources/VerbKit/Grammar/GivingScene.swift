/// One picture in the giving and receiving lessons: a verb (あげる, くれる, もらう) and the person
/// shown opposite 田中さん. It says which way the gift goes, who is the subject, which particles
/// the two people take, and the sentence that describes it.
public struct GivingScene: Equatable, Sendable {
    /// A gift (花をあげる), or a favour with the て-form (教えてあげる).
    public enum Kind: CaseIterable, Sendable {
        case gift, favour

        /// The kind a lesson's diagram shows; nil for a lesson without one.
        public init?(lessonID: String) {
            switch lessonID {
            case "giving-receiving": self = .gift
            case "te-giving-receiving": self = .favour
            default: return nil
            }
        }
    }

    public enum Verb: CaseIterable, Sendable {
        case ageru, kureru, morau

        public var dictionaryForm: String {
            switch self {
            case .ageru: "あげる"
            case .kureru: "くれる"
            case .morau: "もらう"
            }
        }

        func past(casual: Bool) -> String {
            switch self {
            case .ageru: casual ? "あげた" : "あげました"
            case .kureru: casual ? "くれた" : "くれました"
            case .morau: casual ? "もらった" : "もらいました"
            }
        }
    }

    /// Who is shown opposite the partner: me (私, ぼく or おれ, which differ only in tone), my
    /// family, or someone on neither side. ぼく and おれ are in kana: the furigana data has no
    /// reading for 僕 and 俺.
    public enum Person: CaseIterable, Sendable {
        case me, boku, ore, family, other

        public var name: String {
            switch self {
            case .me: "私"
            case .boku: "ぼく"
            case .ore: "おれ"
            case .family: "妹"
            case .other: "マリアさん"
            }
        }

        /// True for every way of saying "I".
        public var isMe: Bool { self == .me || self == .boku || self == .ore }

        public var isMySide: Bool { self != .other }
    }

    public static let partner = "田中さん"

    public var kind: Kind
    public var verb: Verb
    public var person: Person

    public init(kind: Kind, verb: Verb, person: Person) {
        self.kind = kind
        self.verb = verb
        self.person = person
    }

    /// くれる only comes to me or my side, so it can't describe two other people.
    public var isPossible: Bool { verb != .kureru || person.isMySide }

    /// True when the gift goes from the person to the partner.
    public var personGives: Bool { verb == .ageru }

    public var personIsSubject: Bool { verb != .kureru }

    public var personParticle: String { personIsSubject ? "は" : "に" }
    public var partnerParticle: String { personIsSubject ? "に" : "が" }

    /// The verb as the sentence writes it: あげました, 教えてあげました; plain (あげた) with おれ,
    /// which is casual.
    public var verbForm: String { (kind == .favour ? "教えて" : "") + verb.past(casual: person == .ore) }

    /// The sentence for the picture, subject first; nil when the verb can't describe it.
    public var sentence: String? { beforeVerb.map { $0 + verbForm + "。" } }

    /// Where `verbForm` sits in `sentence`, in characters.
    public var emphasis: Range<Int>? { beforeVerb.map { $0.count..<($0.count + verbForm.count) } }

    private var beforeVerb: String? {
        guard isPossible else { return nil }
        let person = person.name + personParticle, partner = Self.partner + partnerParticle
        return (personIsSubject ? person + partner : partner + person) + (kind == .gift ? "花を" : "日本語を")
    }
}
