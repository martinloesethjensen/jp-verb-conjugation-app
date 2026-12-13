import XCTest
@testable import VerbKit

final class GivingSceneTests: XCTestCase {
    private func dataURL(_ name: String) -> URL {
        URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent().deletingLastPathComponent()
            .appendingPathComponent("data").appendingPathComponent(name)
    }

    private func sentence(_ kind: GivingScene.Kind, _ verb: GivingScene.Verb, _ person: GivingScene.Person) -> String? {
        GivingScene(kind: kind, verb: verb, person: person).sentence
    }

    func testOnlyTheTwoGivingLessonsHaveADiagram() {
        XCTAssertEqual(GivingScene.Kind(lessonID: "giving-receiving"), .gift)
        XCTAssertEqual(GivingScene.Kind(lessonID: "te-giving-receiving"), .favour)
        XCTAssertNil(GivingScene.Kind(lessonID: "te-kudasai"))
    }

    func testTheLessonsExistInTheRealData() throws {
        let data = try Data(contentsOf: dataURL("grammar.json"))
        let lessons = try JSONDecoder().decode(GrammarDataFile.self, from: data).grammar.map(\.id)
        XCTAssertEqual(lessons.compactMap(GivingScene.Kind.init(lessonID:)), [GivingScene.Kind.gift, .favour])
    }

    func testGiftSentences() {
        XCTAssertEqual(sentence(.gift, .ageru, .me), "私は田中さんに花をあげました。")
        XCTAssertEqual(sentence(.gift, .kureru, .me), "田中さんが私に花をくれました。")
        XCTAssertEqual(sentence(.gift, .morau, .me), "私は田中さんに花をもらいました。")
        XCTAssertEqual(sentence(.gift, .kureru, .family), "田中さんが妹に花をくれました。")
        XCTAssertEqual(sentence(.gift, .ageru, .other), "マリアさんは田中さんに花をあげました。")
        XCTAssertEqual(sentence(.gift, .morau, .other), "マリアさんは田中さんに花をもらいました。")
    }

    func testFavourSentences() {
        XCTAssertEqual(sentence(.favour, .ageru, .family), "妹は田中さんに日本語を教えてあげました。")
        XCTAssertEqual(sentence(.favour, .kureru, .me), "田中さんが私に日本語を教えてくれました。")
        XCTAssertEqual(sentence(.favour, .morau, .me), "私は田中さんに日本語を教えてもらいました。")
    }

    func testBokuAndOreFollowTheSameRulesAsWatashi() {
        for verb in GivingScene.Verb.allCases {
            let me = GivingScene(kind: .gift, verb: verb, person: .me)
            for person in [GivingScene.Person.boku, .ore] {
                let scene = GivingScene(kind: .gift, verb: verb, person: person)
                XCTAssertTrue(person.isMe && scene.isPossible)
                XCTAssertEqual(scene.personGives, me.personGives)
                XCTAssertEqual(scene.personParticle, me.personParticle)
            }
        }
        XCTAssertEqual(sentence(.gift, .ageru, .boku), "ぼくは田中さんに花をあげました。")
    }

    func testOreTakesThePlainForm() {
        XCTAssertEqual(sentence(.gift, .ageru, .ore), "おれは田中さんに花をあげた。")
        XCTAssertEqual(sentence(.gift, .kureru, .ore), "田中さんがおれに花をくれた。")
        XCTAssertEqual(sentence(.favour, .morau, .ore), "おれは田中さんに日本語を教えてもらった。")
    }

    func testKureruNeedsMeOrMyFamily() {
        for kind in GivingScene.Kind.allCases {
            for verb in GivingScene.Verb.allCases {
                for person in GivingScene.Person.allCases {
                    let scene = GivingScene(kind: kind, verb: verb, person: person)
                    XCTAssertEqual(scene.isPossible, !(verb == .kureru && person == .other))
                    XCTAssertEqual(scene.sentence == nil, !scene.isPossible)
                }
            }
        }
    }

    func testDirectionSubjectAndParticles() {
        let scenes = GivingScene.Verb.allCases.map { GivingScene(kind: .gift, verb: $0, person: .me) }
        XCTAssertEqual(scenes.map(\.personGives), [true, false, false])
        XCTAssertEqual(scenes.map(\.personIsSubject), [true, false, true])
        XCTAssertEqual(scenes.map(\.personParticle), ["は", "に", "は"])
        XCTAssertEqual(scenes.map(\.partnerParticle), ["に", "が", "に"])
    }

    func testTheUnderlineCoversTheVerb() throws {
        for kind in GivingScene.Kind.allCases {
            for verb in GivingScene.Verb.allCases {
                for person in [GivingScene.Person.me, .ore] {
                    let scene = GivingScene(kind: kind, verb: verb, person: person)
                    let text = Array(try XCTUnwrap(scene.sentence)), range = try XCTUnwrap(scene.emphasis)
                    XCTAssertEqual(String(text[range]), scene.verbForm)
                }
            }
        }
    }
}
