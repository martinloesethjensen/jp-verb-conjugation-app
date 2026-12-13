import XCTest
@testable import VerbKit

/// Particle lessons (`"topic": "particles"`): the Particles chip, their underlines and the particle
/// quiz's link to the lesson that teaches a particle.
final class ParticleLessonTests: XCTestCase {
    private func lesson(
        _ id: String, title: String, topic: GrammarTopic? = .particles, jlpt: JLPTLevel? = .n5,
        examples: [GrammarExample] = []
    ) -> GrammarPoint {
        GrammarPoint(
            id: id, title: title, summary: "s", jlpt: jlpt,
            usages: [GrammarUsage(heading: "h", explanation: "e", examples: examples)],
            attachment: [], conjugations: [], pitfalls: [], related: [], topic: topic
        )
    }

    private func decode(_ json: String) throws -> GrammarPoint {
        try JSONDecoder().decode(GrammarPoint.self, from: Data(json.utf8))
    }

    private let base = #""id":"x","title":"は・が","summary":"s","usages":[],"attachment":[],"conjugations":[],"pitfalls":[],"related":[]"#

    // MARK: Topic

    func testTopicDecodesAndUnknownValuesAreIgnored() throws {
        XCTAssertEqual(try decode("{\(base),\"topic\":\"particles\"}").topic, .particles)
        XCTAssertNil(try decode("{\(base),\"topic\":\"keigo\"}").topic)
        XCTAssertNil(try decode("{\(base)}").topic)
    }

    func testAParticleLessonsParticlesComeFromItsTitle() {
        XCTAssertEqual(lesson("a", title: "から・まで").particles, ["から", "まで"])
        XCTAssertEqual(lesson("b", title: "を").particles, ["を"])
        XCTAssertEqual(lesson("c", title: "〜ませんか", topic: nil).particles, [])
    }

    func testParticleLessonsKeepFileOrderWithinTheLevels() {
        let points = [
            lesson("wa-ga", title: "は・が"),
            lesson("teiru", title: "ている", topic: nil),
            lesson("ni-de", title: "に・で", jlpt: .n4),
            lesson("wo", title: "を"),
        ]
        XCTAssertEqual(points.particleLessons(in: LevelSettings()).map(\.id), ["wa-ga", "ni-de", "wo"])
        XCTAssertEqual(points.particleLessons(in: LevelSettings(hidden: [.n4])).map(\.id), ["wa-ga", "wo"])
    }

    // MARK: Underline

    func testAParticleLessonUnderlinesItsOwnMarkedParticle() {
        let example = GrammarExample(jp: "私は猫が好きです。", en: "e", particleBlanks: [
            ParticleBlank(particle: "は", at: 1), ParticleBlank(particle: "が", at: 3),
        ])
        XCTAssertEqual(GrammarHighlight.range(of: example, patterns: [], particles: ["が"]), 3..<4)
        XCTAssertEqual(GrammarHighlight.range(of: example, patterns: [], particles: ["を"]), nil)
    }

    /// The earlier particle in `particles` wins, wherever it sits: a usage about が lists が first.
    func testParticlesAreTriedInTheOrderGiven() {
        let example = GrammarExample(jp: "私は猫が好きです。", en: "e", particleBlanks: [
            ParticleBlank(particle: "は", at: 1), ParticleBlank(particle: "が", at: 3),
        ])
        XCTAssertEqual(GrammarHighlight.range(of: example, patterns: [], particles: ["が", "は"]), 3..<4)
        XCTAssertEqual(GrammarHighlight.range(of: example, patterns: [], particles: ["は", "が"]), 1..<2)
    }

    func testAUsageNamingAParticleListsItFirst() {
        let lesson = lesson("wa-ga", title: "は・が")
        XCTAssertEqual(lesson.particles(forUsage: "Words that take が"), ["が", "は"])
        XCTAssertEqual(lesson.particles(forUsage: "は for contrast"), ["は", "が"])
        XCTAssertEqual(lesson.particles(forUsage: "Questions"), ["は", "が"])
    }

    func testOtherLessonsStillUnderlineTheirPattern() {
        let example = GrammarExample(jp: "雨が降っています。", en: "e", particleBlanks: [ParticleBlank(particle: "が", at: 1)])
        XCTAssertEqual(GrammarHighlight.range(of: example, patterns: ["ています"], particles: []), 4..<8)
    }

    // MARK: Quiz link

    func testTheQuizLinksAParticleToTheLessonThatTeachesIt() throws {
        let rain = GrammarExample(id: "teiru-1", jp: "雨が降っています。", en: "It's raining.",
                                  particleBlanks: [ParticleBlank(particle: "が", at: 1)])
        let grammar = [
            lesson("teiru", title: "ている・てある", topic: nil, examples: [rain]),
            lesson("particle-wa-ga", title: "は・が"),
        ]
        let question = try XCTUnwrap(buildParticleQuestions(grammar: grammar, verbs: [], count: 10).first)
        XCTAssertEqual(question.source, .grammar("particle-wa-ga"))
        XCTAssertEqual(question.sourceTitle, "は・が")
    }

    func testWithoutAParticleLessonTheQuizLinksTheExamplesPage() throws {
        let rain = GrammarExample(id: "teiru-1", jp: "雨が降っています。", en: "It's raining.",
                                  particleBlanks: [ParticleBlank(particle: "が", at: 1)])
        let grammar = [lesson("teiru", title: "ている・てある", topic: nil, examples: [rain])]
        let question = try XCTUnwrap(buildParticleQuestions(grammar: grammar, verbs: [], count: 10).first)
        XCTAssertEqual(question.source, .grammar("teiru"))
    }

    func testALessonsOwnQuizStillLinksToOtherParticleLessons() throws {
        let station = GrammarExample(id: "wo-1", jp: "駅で電車を降ります。", en: "e", particleBlanks: [
            ParticleBlank(particle: "で", at: 1), ParticleBlank(particle: "を", at: 4),
        ])
        let wo = lesson("particle-wo", title: "を", examples: [station])
        let niDe = lesson("particle-ni-de", title: "に・で")
        let questions = buildParticleQuestions(grammar: [wo], verbs: [], count: 10, linkingTo: [wo, niDe])
        XCTAssertEqual(questions.count, 2)
        XCTAssertEqual(questions.first { $0.particle == "で" }?.source, .grammar("particle-ni-de"))
        XCTAssertEqual(questions.first { $0.particle == "を" }?.source, .grammar("particle-wo"))
    }
}
