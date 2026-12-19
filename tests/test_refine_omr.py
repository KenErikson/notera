"""Run with the Python interpreter from homr's virtual environment."""
import unittest
import xml.etree.ElementTree as ET
from unittest.mock import Mock, patch

from src import refine_omr as omr


class RecognitionTest(unittest.TestCase):
    def test_beamed_repetition_requires_complete_bar(self):
        measure = ET.fromstring('<measure>' + ''.join(
            f'<note><pitch><step>{step}</step><octave>4</octave></pitch>'
            '<duration>6</duration><voice>1</voice><type>quarter</type></note>'
            for step in 'EFGA') + '<backup><duration>24</duration></backup></measure>')
        marks = [('œ', i*15, (i%4-1)/2, 1) for i in range(8)]
        beams = [(0,45), (60,105)]
        original = ET.tostring(measure)
        omr.rhythm(measure, marks[:-1], beams, 5, 6)
        self.assertEqual(ET.tostring(measure), original)
        omr.rhythm(measure, marks, beams, 5, 6)
        self.assertEqual(''.join(n.text for n in measure.iter('step')), 'EFGAEFGA')
        self.assertEqual([n.text for n in measure.iter('duration')], ['3']*8)
        self.assertEqual([n.text for n in measure.iter('beam')], ['begin','continue','continue','end']*2)
        self.assertIsNone(measure.find('backup'))

    def test_rest_count_and_opening_tempo(self):
        score = ET.fromstring('''<score-partwise><part><measure number="1" width="100">
          <attributes><measure-style><multiple-rest>1</multiple-rest></measure-style></attributes>
          <note><rest measure="yes"/><duration>16</duration></note></measure>
          <measure number="1" width="100"><note><rest/><duration>16</duration></note></measure>
          </part></score-partwise>''')
        page = Mock()
        page.get_textpage.return_value.get_text_bounded.return_value = 'q = 164'
        with patch.object(omr, 'staff_rows', return_value=[(0,200,5,[('3',50,4.6,2)],[])]):
            omr.refine([page], score)
        self.assertEqual(score.findtext('.//multiple-rest'), '3')
        self.assertEqual([m.get('number') for m in score.iter('measure')], ['1','2','3','4'])
        self.assertEqual(score.find('part/measure/sound').get('tempo'), '164')
        self.assertEqual(score.findtext('.//per-minute'), '164')

    def test_disconnected_slur_preserves_short_slur_and_tie(self):
        part = ET.fromstring('''<part><measure><note><notations><slur type="start"/>
          <tied type="start"/><slur type="start" number="2"/></notations></note>
          <note><notations><slur type="stop" number="2"/></notations></note></measure>'''
          + '<measure><note><rest measure="yes"/></note></measure>'*9
          + '<measure><note><notations><slur type="stop"/></notations></note></measure></part>')
        omr.clean_slurs(part)
        self.assertEqual([s.get('number') for s in part.iter('slur')], ['2','2'])
        self.assertIsNotNone(part.find('.//tied'))

    def test_rescan_must_fix_errors_without_losing_notes_or_repeats(self):
        def scan(duration, repeat=True):
            score = ET.fromstring(f"""<score-partwise><part><measure>
              <attributes><divisions>1</divisions><time><beats>4</beats>
              <beat-type>4</beat-type></time></attributes>
              <note><pitch><step>A</step><octave>4</octave></pitch>
              <duration>{duration}</duration></note></measure></part></score-partwise>""")
            if repeat:
                ET.SubElement(score.find(".//measure"), "repeat", direction="backward")
            return score

        first = scan(2)
        self.assertEqual(omr.defects(first), 1)
        self.assertEqual(omr.defects(scan(4)), 0)
        self.assertTrue(omr.better_scan(first, scan(4)))
        self.assertFalse(omr.better_scan(first, scan(2)))
        self.assertFalse(omr.better_scan(first, scan(4, False)))
        missing = scan(4)
        missing.find(".//pitch").tag = "rest"
        self.assertFalse(omr.better_scan(first, missing))
        first.find(".//measure").set("implicit", "yes")
        self.assertEqual(omr.defects(first), 0)

    def test_conflicting_flat_glyphs_preserve_key_change(self):
        def bar(fifths):
            return ET.fromstring(f"""<measure><attributes><key><fifths>{fifths}</fifths>
              </key></attributes><note><pitch><step>E</step><alter>-1</alter>
              <octave>4</octave></pitch></note></measure>""")
        flat = ("b", 20, 1.4, 2.4)
        row = (0, 100, 5, [flat], [])
        second = bar(-2)
        systems = [[bar(-1)], [second]]
        omr.check_flats([row, (0, 100, 5, [flat, flat], [])], systems)
        self.assertEqual(second.findtext(".//fifths"), "-2")
        omr.check_flats([row, row], systems)
        self.assertEqual(second.findtext(".//fifths"), "-1")
        self.assertIsNone(second.find(".//alter"))

    def test_pdf_breaks_tie_and_vetoes_worse_scan(self):
        def scan(step, duration=1):
            return ET.fromstring(f"""<score-partwise><part><measure width="100">
              <attributes><divisions>1</divisions><time><beats>1</beats>
              <beat-type>4</beat-type></time></attributes>
              <note><pitch><step>{step}</step><octave>4</octave></pitch>
              <duration>{duration}</duration><type>quarter</type></note>
              </measure></part></score-partwise>""")

        rows = [(0, 100, 5, [("œ", 40, -.5, 1)], [])]
        self.assertEqual(omr.pdf_errors(scan("F"), rows), 1)
        self.assertEqual(omr.pdf_errors(scan("E"), rows), 0)
        self.assertTrue(omr.better_scan(scan("F"), scan("E"), rows))
        self.assertFalse(omr.better_scan(scan("E", 2), scan("F"), rows))
        self.assertTrue(omr.better_scan(scan("E", 2), scan("F"), []))
        self.assertFalse(omr.better_scan(scan("F"), scan("E"), []))

    def test_pdf_sequence_survives_missing_rest(self):
        row = (0, 100, 5, [("œ", 10, -.5, 1), ("‰", 20, 1, 2),
                           ("œ", 30, 0, 1), ("3", 60, 4.5, 2)], [(10, 30)])
        expected = omr.printed_events(row)
        self.assertEqual(expected, [(0, "eighth"), ("rest", "eighth"),
                                    (1, "eighth"), ("bars", "3")])
        self.assertEqual(omr.distance(expected, expected[:1]+expected[2:]), 1)

    def test_opening_repeat_requires_aligned_pair_before_music(self):
        measure = ET.fromstring('<measure><print/><attributes/><note/></measure>')
        marks = [("™", 34, 1.4, .37), ("œ", 48, 3, 1)]
        row = (0, 100, 5, marks, [])
        omr.opening_repeat(row, measure)
        self.assertIsNone(measure.find("barline"))
        marks.append(("™", 34, 2.4, .37))
        omr.opening_repeat(row, measure)
        omr.opening_repeat(row, measure)
        self.assertEqual(len(measure.findall("barline")), 1)
        self.assertEqual(measure[1].find("repeat").get("direction"), "forward")

    def test_recovered_rest_breaks_playback_and_printed_ties(self):
        measure = ET.fromstring('<measure>' + ''.join(
            '<note><pitch><step>E</step><octave>4</octave></pitch>'
            f'<duration>4</duration><tie type="{kind}"/><type>half</type>'
            f'<notations><tied type="{kind}"/></notations></note>'
            for kind in ("start", "stop")) + '</measure>')
        marks = [("œ", 10, -.5, 1), ("Œ", 25, 0, 1), ("˙", 40, -.5, 1)]
        omr.rhythm(measure, marks, [], 5, 2)
        self.assertIsNotNone(measure.find("note/rest"))
        self.assertIsNone(measure.find(".//tie"))
        self.assertIsNone(measure.find(".//tied"))

    def test_recovered_last_note_requires_matching_tie_stop(self):
        note = ET.fromstring('<note><pitch><step>A</step><octave>4</octave></pitch>'
                             '<duration>1</duration><type>eighth</type></note>')
        following = ET.fromstring('<measure><note><pitch><step>G</step><octave>4</octave>'
                                  '</pitch><tie type="stop"/><notations><tied type="stop"/>'
                                  '</notations></note></measure>')
        omr.complete_tie(note, following)
        self.assertIsNone(note.find("tie"))
        following.find(".//step").text = "A"
        omr.complete_tie(note, following)
        self.assertIsNotNone(note.find("tie[@type='start']"))
        self.assertIsNotNone(note.find("notations/tied[@type='start']"))


class CombinedRecognitionTest(unittest.TestCase):
    def score(self, *bars, divisions=1):
        root = ET.fromstring("<score-partwise><part/></score-partwise>")
        for i, events in enumerate(bars, 1):
            bar = ET.SubElement(root.find("part"), "measure", number=str(i), width="100")
            if i == 1:
                bar.append(ET.fromstring(f"""<attributes><divisions>{divisions}</divisions>
                    <time><beats>4</beats><beat-type>4</beat-type></time></attributes>"""))
            for step in events:
                note = ET.SubElement(bar, "note")
                if step == "-":
                    ET.SubElement(note, "rest")
                else:
                    note.append(ET.fromstring(f"<pitch><step>{step}</step><octave>4</octave></pitch>"))
                ET.SubElement(note, "duration").text = str(divisions)
                ET.SubElement(note, "type").text = "quarter"
        return root

    def test_complementary_timing_errors_and_different_divisions(self):
        first = self.score("CDE", "FGAB", divisions=2)
        other = self.score("CDE", "FGAB", divisions=6)
        donor = other.find("part/measure/note")
        donor.find("duration").text = "12"
        donor.find("type").text = "half"
        other.findall("part/measure")[1].find("note/duration").text = "3"
        ET.SubElement(first.find(".//note"), "lyric")
        self.assertEqual((omr.defects(first), omr.defects(other)), (1, 1))
        omr.combine(first, other)
        self.assertEqual(omr.defects(first), 0)
        self.assertEqual(first.findtext(".//duration"), "4")
        self.assertEqual(first.findtext(".//type"), "half")
        self.assertIsNotNone(first.find(".//lyric"))

    def test_missing_rest_between_matching_notes(self):
        first = self.score("CDF")
        omr.combine(first, self.score("CD-F", divisions=4))
        self.assertEqual(omr.defects(first), 0)
        self.assertIsNotNone(first.findall(".//note")[2].find("rest"))

    def test_pitch_and_missing_note_require_pdf_evidence(self):
        row = (0, 100, 5, [("œ", 15*i, (i-3)/2, 1) for i in range(4)], [])
        other = self.score("CDEF")
        for events in ("CDF", "CDGF"):
            first = self.score(events)
            original = ET.tostring(first)
            omr.combine(first, other)
            self.assertEqual(ET.tostring(first), original)
            omr.combine(first, other, [row])
            self.assertEqual("".join(n.text for n in first.iter("step")), "CDEF")
            self.assertEqual(omr.defects(first), 0)

    def test_ambiguous_music_is_unchanged(self):
        for tag in ("chord", "grace", "time-modification"):
            first = self.score("CDF")
            ET.SubElement(first.find(".//note"), tag)
            original = ET.tostring(first)
            omr.combine(first, self.score("CD-F"))
            self.assertEqual(ET.tostring(first), original)
        for other in (self.score("CD-F", "GABC"), self.score("CG-F"), self.score("CD-F")):
            first = self.score("CDF")
            first.find("part/measure").set("implicit", "yes")
            original = ET.tostring(first)
            omr.combine(first, other)
            self.assertEqual(ET.tostring(first), original)


class PrintedLayoutTest(unittest.TestCase):
    def test_staff_height_and_double_barlines(self):
        # A leading repeat, an unrelated stem, a double bar, and a final bar.
        strokes = [(20, -1, 22, 21, 2), (23, -1, 25, 21, 2),
                   (40, 4, 41, 22, 2), (60, -1, 62, 21, 2),
                   (63, -2, 67, 22, 2), (99, -1, 101, 21, 2)]
        self.assertEqual(omr.bar_widths(strokes, 0, 100, 0, 5), [65, 35])
        self.assertEqual(omr.bar_widths(strokes[:-1], 0, 100, 0, 5), [])

    def test_rehearsal_vector_lines_without_recognized_symbols(self):
        if not omr.pdfium:
            self.skipTest("PDFium unavailable")
        part = ET.fromstring("<part>" + "<measure/>"*8 + "</part>")
        with omr.pdfium.PdfDocument("fixtures/rehearsal.pdf") as doc:
            _, measured = omr.read_print(doc, part)
        self.assertTrue(measured)
        self.assertEqual([len(s) for s in omr.score_systems(part)], [4, 4])
        self.assertGreater(float(part[0].get("width")), float(part[1].get("width")))

    def test_incomplete_measure_map_keeps_existing_layout(self):
        part = ET.fromstring('<part><measure width="35"/><measure><print new-system="yes"/></measure></part>')
        original = ET.tostring(part)
        self.assertFalse(omr.apply_layout(part, [[[25, 25], [30]]]))
        self.assertEqual(ET.tostring(part), original)
        self.assertTrue(omr.apply_layout(part, [[[30]], [[40]]]))
        self.assertEqual(part[1].find("print").attrib, {"new-page": "yes"})

    def test_measure_evidence_does_not_shift_after_a_missing_note(self):
        score = CombinedRecognitionTest().score("CDF", "CDEF")
        donor = CombinedRecognitionTest().score("CDEF", "CDGF")
        marks = [("œ", 10+i*20, (i-3)/2, 1) for i in range(4)]
        row = (0, 200, 5, marks + [("œ", 120, -.5, 1)], [])
        omr.combine(score, donor, [row], measured=True)
        self.assertEqual(["".join(n.text for n in bar.iter("step"))
                          for bar in score.iter("measure")], ["CDEF", "CDEF"])
