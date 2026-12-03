import json
import unittest
from pathlib import Path

import form_catalogue as fc
import update_data as ud

ROOT = Path(__file__).resolve().parent.parent
DATA = ROOT / "data"
BUNDLED_FORMS_JSON = ud.DEFAULT_BUNDLED_FORMS_PATH


class CatalogueInvariantTests(unittest.TestCase):
    def test_catalogue_is_sound(self):
        self.assertEqual(fc.problems(), [])

    def test_ids_are_unique(self):
        ids = [s.id for s in fc.FORMS]
        self.assertEqual(len(ids), len(set(ids)))

    def test_every_family_has_forms(self):
        used = {s.family for s in fc.FORMS}
        self.assertEqual(used, {family_id for family_id, _ in fc.FAMILIES})

    def test_a_problem_is_reported_for_an_unknown_family(self):
        bad = fc.FormSpec(id="x", family="nope")
        original = fc.FORMS
        try:
            fc.FORMS = original + (bad,)
            self.assertTrue(any("unknown family" in p for p in fc.problems()))
        finally:
            fc.FORMS = original

    def test_only_the_nine_core_forms_are_authored_and_searchable(self):
        core = ["masu_pos", "masu_neg", "masu_past", "masu_past_neg", "te",
                "short_pos", "short_neg", "short_past", "short_past_neg"]
        self.assertEqual(fc.ids("verb", source="authored"), core)
        self.assertEqual([s.id for s in fc.FORMS if s.search], core)

    def test_labels_are_built_from_facets(self):
        self.assertEqual(fc.spec("masu_past").label, "Polite · past")
        self.assertEqual(fc.spec("te").label, "て-form")
        self.assertEqual(fc.spec("short_past_neg").label, "Plain · past · negative")
        self.assertEqual(fc.spec("pot_masu_past_neg").label, "Potential · polite · past · negative")
        self.assertEqual(fc.spec("teiru_te").label, "ている · て-form")
        self.assertEqual(fc.spec("nd_casual_neg").label, "んです · casual · negative")
        self.assertEqual(fc.spec("nagara").label, "ながら")

    def test_published_json_leaves_out_unset_facets(self):
        published = fc.spec("te").to_json()
        self.assertNotIn("polarity", published)
        self.assertNotIn("grammar", published)
        self.assertEqual(published["role"], "connective")


class CatalogueMatchesRulesTests(unittest.TestCase):
    """The script's tables hold endings; the catalogue holds ids and order."""

    def test_nd_tables_cover_exactly_the_nd_family(self):
        self.assertEqual([name for name, _, _ in ud.ND_FIELDS], fc.ids("verb", family="nd"))

    def test_potential_tables_cover_exactly_the_potential_family(self):
        self.assertEqual(ud.POTENTIAL_FIELDS[0], "potential")
        self.assertEqual(
            [name for name, _ in ud.POTENTIAL_CONJUGATIONS], ud.POTENTIAL_FIELDS[1:]
        )

    def test_auxiliary_tables_cover_exactly_the_auxiliary_family(self):
        table = ud.TE_AUXILIARY_FIELDS + ud.STEM_AUXILIARY_FIELDS
        self.assertEqual(table, fc.ids("verb", family="auxiliary"))

    def test_other_forms_table_covers_exactly_the_other_family(self):
        self.assertEqual(ud.OTHER_FORM_FIELDS, fc.ids("verb", family="other"))
        for spellings in ud.IRREGULAR_OTHER_FORMS.values():
            self.assertEqual(len(spellings), len(ud.BASE_OTHER_FIELDS))
        for kept in ud.PARTIAL_OTHER_FORMS.values():
            self.assertTrue(kept <= set(ud.BASE_OTHER_FIELDS))
        # The fields extra_forms builds are the rest of the family, in catalogue order.
        extras = [name for name in ud.OTHER_FORM_FIELDS if name not in ud.BASE_OTHER_FIELDS]
        self.assertEqual(len(extras), 16)
        self.assertTrue(set(ud.EXTRA_NEEDS) <= set(extras))

    def test_every_derived_form_has_a_rule(self):
        covered = (
            [name for name, _, _ in ud.ND_FIELDS] + ud.POTENTIAL_FIELDS + ud.AUXILIARY_FIELDS
            + ud.OTHER_FORM_FIELDS
        )
        self.assertEqual(sorted(covered), sorted(fc.ids("verb", source="derived")))

    def test_plain_and_te_forms_apply_to_every_class(self):
        for form_id in ("short_pos", "short_neg", "short_past", "short_past_neg", "te"):
            self.assertEqual(fc.spec(form_id).applies_to, fc.WORD_CLASSES, form_id)


class CheckVerbFormsTests(unittest.TestCase):
    def doc(self, forms=None, example_form="te"):
        return {"verbs": [{
            "dict": "たべる",
            "forms": forms or {"te": "たべて"},
            "examples": [{"form": example_form, "jp": "x", "en": "y"}],
        }]}

    def test_known_forms_pass(self):
        self.assertEqual(ud.check_verb_forms(self.doc()), [])

    def test_an_unknown_form_is_reported(self):
        problems = ud.check_verb_forms(self.doc(forms={"te": "たべて", "tei": "x"}))
        self.assertEqual(len(problems), 1)
        self.assertIn("unknown form 'tei'", problems[0])

    def test_an_example_with_an_unknown_form_is_reported(self):
        problems = ud.check_verb_forms(self.doc(example_form="nope"))
        self.assertIn("example uses unknown form 'nope'", problems[0])

    def test_an_example_may_use_any_verb_form(self):
        self.assertEqual(ud.check_verb_forms(self.doc(example_form="pot_masu_neg")), [])


class CheckExampleFormsTests(unittest.TestCase):
    def doc(self, example_form, forms=None):
        return {"verbs": [{
            "dict": "しぬ",
            "forms": forms or {"te": "しんで", "tai": "しにたい"},
            "examples": [{"form": example_form, "jp": "x", "en": "y"}],
        }]}

    def test_an_example_may_use_a_non_basic_form_the_verb_has(self):
        self.assertEqual(ud.check_example_forms(self.doc("tai")), [])

    def test_an_example_with_a_form_the_verb_lacks_is_reported(self):
        problems = ud.check_example_forms(self.doc("volitional"))
        self.assertEqual(problems, ["しぬ: example uses form 'volitional', which the verb does not have"])

    def test_an_example_with_an_empty_form_is_reported(self):
        self.assertEqual(len(ud.check_example_forms(self.doc("tai", forms={"tai": ""}))), 1)

    def test_an_example_with_an_excluded_form_is_reported(self):
        verb = {"type": "u", "dict": "しぬ", "forms": {
            "masu_pos": "しにます", "te": "しんで", "short_pos": "しぬ", "short_neg": "しなない",
            "short_past": "しんだ"}, "examples": [{"form": "nasai", "jp": "x", "en": "y"}]}
        doc = {"verbs": [verb]}
        ud.apply_other_forms(doc)
        self.assertNotIn("nasai", verb["forms"])
        self.assertIn("'nasai'", ud.check_example_forms(doc)[0])

    def test_every_shipped_example_uses_a_form_its_verb_has(self):
        doc = json.loads((DATA / "verbs.json").read_text(encoding="utf-8"))
        self.assertEqual(ud.check_verb_forms(doc), [])
        self.assertEqual(ud.check_example_forms(doc), [])


class RealDataTests(unittest.TestCase):
    def test_data_is_up_to_date(self):
        """The golden check: regenerating the repo's data changes nothing."""
        code, messages = ud.run(DATA, check=True, bundled_forms_path=BUNDLED_FORMS_JSON)
        self.assertEqual((code, messages), (0, ["data is up to date"]))

    def test_forms_json_is_the_generated_catalogue(self):
        self.assertEqual((DATA / "forms.json").read_text(encoding="utf-8"), ud.dump_forms())

    def test_the_bundled_copy_is_the_published_file_with_its_manifest_entry(self):
        self.assertEqual(BUNDLED_FORMS_JSON.read_bytes(), (DATA / "forms.json").read_bytes())
        manifest = json.loads((DATA / "manifest.json").read_text(encoding="utf-8"))
        sidecar = json.loads(ud.bundled_forms_manifest_path(BUNDLED_FORMS_JSON).read_text(encoding="utf-8"))
        self.assertEqual(sidecar, {"version": manifest["forms"]["version"], "sha256": manifest["forms"]["sha256"]})

    def test_every_verb_key_is_known_and_in_catalogue_order(self):
        verbs = json.loads((DATA / "verbs.json").read_text(encoding="utf-8"))["verbs"]
        order = [s.id for s in fc.FORMS]
        for verb in verbs:
            keys = list(verb["forms"])
            self.assertEqual(keys, sorted(keys, key=order.index), verb["dict"])

    def test_every_verb_has_the_nine_core_forms(self):
        verbs = json.loads((DATA / "verbs.json").read_text(encoding="utf-8"))["verbs"]
        for verb in verbs:
            for key in fc.ids("verb", source="authored"):
                self.assertTrue(verb["forms"].get(key), f"{verb['dict']}: {key}")

    def test_every_grammar_link_is_a_lesson(self):
        grammar = json.loads((DATA / "grammar.json").read_text(encoding="utf-8"))["grammar"]
        lessons = {point["id"] for point in grammar}
        for s in fc.FORMS:
            if s.grammar is not None:
                self.assertIn(s.grammar, lessons, s.id)

    def test_an_auxiliary_links_to_a_lesson_that_teaches_it(self):
        # "What form is this?" opens this lesson, so it must mention the auxiliary
        # (ながら moved out of the てみる lesson into its own).
        grammar = json.loads((DATA / "grammar.json").read_text(encoding="utf-8"))["grammar"]
        text = {point["id"]: json.dumps(point, ensure_ascii=False) for point in grammar}
        for s in fc.FORMS:
            if s.family == "auxiliary" and s.grammar is not None:
                self.assertIn(s.name, text[s.grammar], f"{s.id} links to {s.grammar}")


if __name__ == "__main__":
    unittest.main()
