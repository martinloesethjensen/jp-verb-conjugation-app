public enum GrammarRegister: String, Codable, Hashable, Sendable {
    case polite
    case casual
    case formal
}

public struct GrammarExample: Codable, Hashable, Sendable {
    /// The example's stable id from the data ("ccan6y"); nil in older data and in previews.
    public var id: String?
    public var jp: String
    public var en: String
    /// Particles the particle quiz may blank. Empty for most examples.
    public var particleBlanks: [ParticleBlank]

    public init(id: String? = nil, jp: String, en: String, particleBlanks: [ParticleBlank] = []) {
        self.id = id
        self.jp = jp
        self.en = en
        self.particleBlanks = particleBlanks
    }

    enum CodingKeys: String, CodingKey {
        case id, jp, en
        case particleBlanks = "particle_blanks"
    }

    /// `id` and `particle_blanks` may be omitted from the JSON.
    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decodeIfPresent(String.self, forKey: .id)
        jp = try c.decode(String.self, forKey: .jp)
        en = try c.decode(String.self, forKey: .en)
        particleBlanks = try c.decodeBlanks(forKey: .particleBlanks)
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encodeIfPresent(id, forKey: .id)
        try c.encode(jp, forKey: .jp)
        try c.encode(en, forKey: .en)
        try c.encodeBlanks(particleBlanks, forKey: .particleBlanks)
    }
}

public struct GrammarUsage: Codable, Hashable, Sendable {
    public var heading: String
    public var explanation: String
    public var examples: [GrammarExample]
    /// This usage's own level, when it differs from the lesson's. Nil means the lesson's level
    /// applies; read the effective level with `GrammarPoint.level(of:)`.
    public var jlpt: JLPTLevel?

    public init(heading: String, explanation: String, examples: [GrammarExample], jlpt: JLPTLevel? = nil) {
        self.heading = heading
        self.explanation = explanation
        self.examples = examples
        self.jlpt = jlpt
    }
}

/// How the ending attaches to one word class. `condition` narrows a rule
/// to part of a class (e.g. na-adjectives in the non-past affirmative
/// take なんです, but in the past take だったんです).
public struct AttachmentRule: Codable, Hashable, Sendable {
    public var wordClass: WordClass
    public var condition: String?
    public var pattern: String
    public var example: String
    public var note: String?
    /// The building blocks the pattern attaches to. Empty for a rule that is free text only.
    public var slots: [GrammarSlot]
    /// For な-adjectives and nouns in the `plain` slot: だ becomes な (しずかなので).
    public var daToNa: Bool
    /// What follows the slot (ので, すぎる). Nil when the rule only tags its slots.
    public var then: String?
    /// The kana row a u-verb's ending moves to (.e for the potential): the lesson shows the
    /// kana-row table for the rule's examples (`KanaRowTable`). Nil for most rules.
    public var kanaRow: KanaRow?

    public init(
        wordClass: WordClass, condition: String? = nil, pattern: String, example: String, note: String? = nil,
        slots: [GrammarSlot] = [], daToNa: Bool = false, then: String? = nil, kanaRow: KanaRow? = nil
    ) {
        self.wordClass = wordClass
        self.condition = condition
        self.pattern = pattern
        self.example = example
        self.note = note
        self.slots = slots
        self.daToNa = daToNa
        self.then = then
        self.kanaRow = kanaRow
    }

    enum CodingKeys: String, CodingKey {
        case wordClass = "word_class"
        case condition
        case pattern
        case example
        case note
        case slots
        case daToNa = "da_to_na"
        case then
        case kanaRow = "kana_row"
    }

    /// The new fields may be absent, so lessons published before slots still decode.
    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        wordClass = try c.decode(WordClass.self, forKey: .wordClass)
        condition = try c.decodeIfPresent(String.self, forKey: .condition)
        pattern = try c.decode(String.self, forKey: .pattern)
        example = try c.decode(String.self, forKey: .example)
        note = try c.decodeIfPresent(String.self, forKey: .note)
        slots = try c.decodeIfPresent([GrammarSlot].self, forKey: .slots) ?? []
        daToNa = try c.decodeIfPresent(Bool.self, forKey: .daToNa) ?? false
        then = try c.decodeIfPresent(String.self, forKey: .then)
        kanaRow = try c.decodeIfPresent(KanaRow.self, forKey: .kanaRow)
    }

    /// The pattern built for `word` in `slot` (しずか + なので), or nil when the rule is for
    /// another class, does not list the slot, has no ending, or the word lacks the form.
    public func build(_ word: SlotSource, slot: GrammarSlot) -> String? {
        guard word.wordClass == wordClass, slots.contains(slot), let then,
              let form = word.form(for: slot, daToNa: daToNa) else { return nil }
        return form + then
    }
}

/// "Don't confuse with": a pattern learners mix this one up with, and how they differ.
public struct GrammarContrast: Codable, Hashable, Sendable {
    public var pattern: String
    /// Another lesson's id, when the pattern has one.
    public var id: String?
    public var explanation: String
    public var examples: [GrammarExample]

    public init(pattern: String, id: String? = nil, explanation: String, examples: [GrammarExample] = []) {
        self.pattern = pattern
        self.id = id
        self.explanation = explanation
        self.examples = examples
    }

    enum CodingKeys: String, CodingKey {
        case pattern, id, explanation, examples
    }

    /// `id` and `examples` may be omitted from the JSON.
    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        pattern = try c.decode(String.self, forKey: .pattern)
        id = try c.decodeIfPresent(String.self, forKey: .id)
        explanation = try c.decode(String.self, forKey: .explanation)
        examples = try c.decodeIfPresent([GrammarExample].self, forKey: .examples) ?? []
    }
}

/// A common mistake or nuance worth calling out ("Watch out" on the
/// detail page). Same shape as a usage, but examples may be empty.
public struct GrammarPitfall: Codable, Hashable, Sendable {
    public var heading: String
    public var explanation: String
    public var examples: [GrammarExample]
    /// The form learners actually produce, without a mark ("静かだので"); the views add the ✗.
    public var wrong: String?

    public init(heading: String, explanation: String, examples: [GrammarExample] = [], wrong: String? = nil) {
        self.heading = heading
        self.explanation = explanation
        self.examples = examples
        self.wrong = wrong
    }

    enum CodingKeys: String, CodingKey {
        case heading, explanation, examples, wrong
    }

    /// `examples` and `wrong` may be omitted from the JSON.
    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        heading = try container.decode(String.self, forKey: .heading)
        explanation = try container.decode(String.self, forKey: .explanation)
        examples = try container.decodeIfPresent([GrammarExample].self, forKey: .examples) ?? []
        wrong = try container.decodeIfPresent(String.self, forKey: .wrong)
    }
}

public struct GrammarConjugation: Codable, Hashable, Sendable {
    public var form: String
    public var register: GrammarRegister
    public var note: String?

    public init(form: String, register: GrammarRegister, note: String? = nil) {
        self.form = form
        self.register = register
        self.note = note
    }
}

/// A grouping for lessons that share a subject (`topic` in grammar.json). A client ignores values
/// it doesn't know.
public enum GrammarTopic: String, Codable, Hashable, Sendable {
    /// A particle lesson, listed under the Grammar tab's Particles chip. Its title names its
    /// particles, split on ・ (から・まで).
    case particles
}

public struct GrammarPoint: Codable, Hashable, Identifiable, Sendable {
    public var id: String
    public var title: String
    public var summary: String
    /// English intents and glosses ("because", "had better") that search ranks with the title.
    /// Empty when the JSON has none.
    public var keywords: [String]
    public var jlpt: JLPTLevel?
    public var usages: [GrammarUsage]
    public var attachment: [AttachmentRule]
    public var conjugations: [GrammarConjugation]
    public var pitfalls: [GrammarPitfall]
    public var related: [String]
    /// Patterns this one is often confused with. Empty for most lessons.
    public var contrasts: [GrammarContrast]
    /// The textbook lessons that teach this point. Empty for most lessons.
    public var taughtIn: [LessonRef]
    /// Set when someone has reviewed this lesson; nil means not yet reviewed.
    public var review: ReviewStamp?
    /// The lesson's grouping, or nil (also for a value this client doesn't know).
    public var topic: GrammarTopic?

    /// A particle lesson's particles, from its title (から・まで → から, まで); empty otherwise.
    public var particles: [String] {
        topic == .particles ? title.components(separatedBy: "・") : []
    }

    /// `particles` with those a usage's heading names first ("Words that take が" → が, は), so its
    /// examples underline the particle the usage is about.
    public func particles(forUsage heading: String) -> [String] {
        let named = particles.filter { heading.contains($0) }
        return named + particles.filter { !named.contains($0) }
    }

    /// The id verb detail pages link to for the んです lesson.
    public static let nDesuID = "n-desu"

    /// The id verb detail pages link to for the potential-form lesson.
    public static let potentialID = "potential"

    /// The id of the transitive/intransitive pairs lesson the verb page's pair card links to.
    public static let verbPairsID = "verb-pairs"

    /// True when the lesson has an attachment rule for verbs. The verb page's
    /// Grammar section lists exactly these lessons.
    public var attachesToVerbs: Bool {
        attachment.contains { $0.wordClass == .verb }
    }

    public init(
        id: String,
        title: String,
        summary: String,
        keywords: [String] = [],
        jlpt: JLPTLevel? = nil,
        usages: [GrammarUsage],
        attachment: [AttachmentRule],
        conjugations: [GrammarConjugation],
        pitfalls: [GrammarPitfall],
        related: [String],
        contrasts: [GrammarContrast] = [],
        taughtIn: [LessonRef] = [],
        review: ReviewStamp? = nil,
        topic: GrammarTopic? = nil
    ) {
        self.id = id
        self.title = title
        self.summary = summary
        self.keywords = keywords
        self.jlpt = jlpt
        self.usages = usages
        self.attachment = attachment
        self.conjugations = conjugations
        self.pitfalls = pitfalls
        self.related = related
        self.contrasts = contrasts
        self.taughtIn = taughtIn
        self.review = review
        self.topic = topic
    }

    enum CodingKeys: String, CodingKey {
        case id, title, summary, keywords, jlpt, usages, attachment, conjugations, pitfalls, related, contrasts, review, topic
        case taughtIn = "taught_in"
    }

    /// `keywords`, `contrasts`, `taught_in`, `review` and `topic` may be omitted from the JSON; a
    /// `topic` this client doesn't know reads as none.
    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        title = try c.decode(String.self, forKey: .title)
        summary = try c.decode(String.self, forKey: .summary)
        keywords = try c.decodeIfPresent([String].self, forKey: .keywords) ?? []
        jlpt = try c.decodeIfPresent(JLPTLevel.self, forKey: .jlpt)
        usages = try c.decode([GrammarUsage].self, forKey: .usages)
        attachment = try c.decode([AttachmentRule].self, forKey: .attachment)
        conjugations = try c.decode([GrammarConjugation].self, forKey: .conjugations)
        pitfalls = try c.decode([GrammarPitfall].self, forKey: .pitfalls)
        related = try c.decode([String].self, forKey: .related)
        contrasts = try c.decodeIfPresent([GrammarContrast].self, forKey: .contrasts) ?? []
        taughtIn = try c.decodeIfPresent([LessonRef].self, forKey: .taughtIn) ?? []
        review = try c.decodeIfPresent(ReviewStamp.self, forKey: .review)
        topic = try c.decodeIfPresent(String.self, forKey: .topic).flatMap(GrammarTopic.init(rawValue:))
    }
}

public struct GrammarDataFile: Codable, Sendable {
    public var version: String
    public var description: String
    public var grammar: [GrammarPoint]
    public var books: [Textbook]

    public init(version: String, description: String, grammar: [GrammarPoint], books: [Textbook] = []) {
        self.version = version
        self.description = description
        self.grammar = grammar
        self.books = books
    }

    enum CodingKeys: String, CodingKey {
        case version, description, grammar, books
    }

    /// `books` may be omitted from the JSON.
    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        version = try c.decode(String.self, forKey: .version)
        description = try c.decode(String.self, forKey: .description)
        grammar = try c.decode([GrammarPoint].self, forKey: .grammar)
        books = try c.decodeIfPresent([Textbook].self, forKey: .books) ?? []
    }
}

public extension Sequence where Element == GrammarPoint {
    /// The lessons that attach to verbs, in the order given (the Grammar tab's
    /// order). Empty until grammar has synced, so callers can hide on empty.
    var attachingToVerbs: [GrammarPoint] {
        filter(\.attachesToVerbs)
    }
}

public extension Array where Element == GrammarPoint {
    /// The particle lessons visible under `levels`, in file order: what the Particles chip lists.
    func particleLessons(in levels: LevelSettings) -> [GrammarPoint] {
        visible(in: levels).filter { $0.topic == .particles }
    }
}
