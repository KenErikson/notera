"""Cross-check solo Audiveris exports against embedded PDF music glyphs."""
import copy
from pathlib import Path
import re
import sys
import xml.etree.ElementTree as ET

try:
    import pypdfium2 as pdfium
except ImportError:
    pdfium = None


def bar_widths(paths, left, right, bottom, space):
    """Measure full-height strokes, ignoring stems and grouping double bars."""
    positions = []
    for x, y, r, top, segments in paths:
        width = r-x
        center = (x+r)/2
        if (segments == 2 and 0 < width < 1.3*space and left < center <= right
                and abs((y+top)/2 - bottom - 2*space) < .1*space
                and abs(top-y-width - 4*space) < .16*space):
            positions.append(center)
    ends = []
    for x in sorted(positions):
        if ends and x - ends[-1] < 1.25*space:
            ends[-1] = x
        else:
            ends.append(x)
    # A leading repeat can sit just after the clef and key signature.
    if ends and ends[0] - left < 7*space:
        ends.pop(0)
    if not ends or right-ends[-1] > 2*space:
        return []
    ends[-1] = right
    widths = [b-a for a, b in zip([left]+ends, ends)]
    return widths if min(widths) > 3*space else []


def apply_layout(part, pages):
    """Only trust a complete map with one printed bar per visible measure."""
    if not pages or not all(pages) or any(not line for page in pages for line in page):
        return False
    visible = [m for m in part.findall("measure")
               if m.get("width") or m.find("note[@print-object='no']/rest") is None
               or m.find(".//multiple-rest") is not None]
    if len(visible) != sum(len(line) for page in pages for line in page):
        return False
    measures = iter(visible)
    for page_index, page in enumerate(pages):
        for line_index, widths in enumerate(page):
            for i, width in enumerate(widths):
                m = next(measures)
                # MusicXML measures widths in tenths of a staff space.
                m.set("width", f"{width:.3f}")
                mark = m.find("print")
                if mark is not None:
                    mark.attrib.pop("new-system", None)
                    mark.attrib.pop("new-page", None)
                if i == 0 and (page_index or line_index):
                    if mark is None:
                        mark = ET.Element("print")
                        m.insert(0, mark)
                    mark.set("new-system" if line_index else "new-page", "yes")
    return True


def staff_rows(page, layout=None):
    # Some engraving programs use legacy music fonts with these character codes.
    text = page.get_textpage()
    glyphs = []
    for i in range(text.count_chars()):
        char = text.get_text_range(i, 1)
        if char in "&bœ˙w‰ŒÓ∑J™0123456789":
            glyphs.append((char, *text.get_charbox(i)))
    paths = [(*obj.get_bounds(), pdfium.raw.FPDFPath_CountSegments(obj.raw))
             for obj in page.get_objects(filter=[pdfium.raw.FPDF_PAGEOBJ_PATH])]
    lines = sorted(((y+top)/2, x, r) for x, y, r, top, n in paths
                   if n == 2 and r-x > page.get_width() / 2 and top-y < 2)
    if len(lines) % 5 or len(lines) > 250:
        return []
    rows = []
    widths = []
    while lines:
        staff, lines = lines[-5:], lines[:-5]
        bottom, left, right = staff[0]
        space = (staff[-1][0] - bottom) / 4
        if space < 2 or any(abs(y-bottom-i*space) > .1*space for i, (y, _, _) in enumerate(staff)):
            return []
        widths.append([w*10/space for w in bar_widths(paths, left, right, bottom, space)])
        marks = [(c, x, (y-bottom)/space, (t-y)/space) for c, x, y, _, t in glyphs
                 if left <= x < right and -3 < (y-bottom)/space < 8]
        if not any(c == "&" and x < left+5*space for c, x, _, _ in marks):
            continue
        beams = [(x, r) for x, y, r, t, n in paths if n == 5 and r-x > 2*space
                 and .35*space < t-y < 2*space and bottom-2*space < y < bottom+5*space]
        rows.append((left, right, space, marks, beams))
    if layout is not None:
        layout.extend(widths)
    return rows if len(rows) == len(widths) else []


def read_print(doc, part):
    layouts = [[] for _ in range(len(doc))]
    pages = [staff_rows(page, layouts[i]) for i, page in enumerate(doc)]
    measured = apply_layout(part, layouts)
    rows = [row for page in pages for row in page] if all(pages) else []
    return rows, measured


def staff_position(pitch):
    octave = int(pitch.findtext("octave"))
    return 7*(octave-4) + "CDEFGAB".index(pitch.findtext("step")) - 2


def rhythm(measure, marks, beams, space, divisions):
    # Only replace a monophonic bar when the printed rhythm fills exactly 4/4
    # and every printed pitch is supported by a recognized pitch in this bar.
    notes = measure.findall("note")
    if not notes or len({n.findtext("voice", "1") for n in notes}) != 1:
        return
    if any(n.tag not in ("note", "backup") for n in list(measure)[
            list(measure).index(notes[0]):list(measure).index(notes[-1])+1]):
        return
    if divisions % 2 or any(measure.find(".//"+tag) is not None
                            for tag in ("chord", "grace", "forward", "accidental")):
        return
    pitched = [n for n in notes if n.find("pitch") is not None]
    events = sorted((x, c, y, h) for c, x, y, h in marks if c in "œ˙‰Œ")
    if not pitched or not events or len(events) > 8:
        return
    voice = notes[0].findtext("voice", "1")
    result = []
    inserted = set()
    index = total = 0
    for x, c, y, h in events:
        beam = None
        dotted = False
        if c in "‰Œ":
            note = ET.fromstring("<note><rest/><duration/><voice>1</voice><type/></note>")
            units = 1 if c == "‰" else 2
        else:
            # Treble staff bottom line = E4. Use notehead centre, not stem height.
            position = round(2*(y+h/2))
            def matches(n):
                pitch = n.find("pitch")
                return position == staff_position(pitch)
            if index < len(pitched) and matches(pitched[index]):
                note = copy.deepcopy(pitched[index])
                index += 1
            else:
                source = next((n for n in pitched if matches(n)), None)
                if source is None:
                    return
                note = ET.fromstring("<note><duration/><voice>1</voice><type/></note>")
                note.insert(0, copy.deepcopy(source.find("pitch")))
                inserted.add(note)
            spans = [(a,b) for a,b in beams if a-space*.3 <= x <= b+space*.3]
            if len(spans) > 1:
                return
            if spans:
                a,b = spans[0]
                beam = "begin" if abs(x-a)<space else "end" if abs(x-b)<space else "continue"
            flagged = any(k == "J" and abs(u-x)<space*.3 for k,u,_,_ in marks)
            dotted = any(k == "™" and 1.4*space < u-x < 2.6*space and abs(v-y)<1.2
                         for k,u,v,_ in marks)
            units = 4 if c == "˙" else 1 if beam or flagged else 2
        if dotted and units == 1:
            return
        duration = units * divisions // 2
        if dotted:
            duration += duration // 2
        total += duration
        if note.find("voice") is not None:
            note.find("voice").text = voice
        note.attrib.pop("default-x", None)
        for tag in ("beam", "dot", "time-modification"):
            for child in note.findall(tag):
                note.remove(child)
        for notation in note.findall("notations"):
            for tuplet in notation.findall("tuplet"):
                notation.remove(tuplet)
        note.find("duration").text = str(duration)
        note.find("type").text = {1:"eighth", 2:"quarter", 4:"half"}[units]
        if dotted:
            note.insert(list(note).index(note.find("type"))+1, ET.Element("dot"))
        if beam:
            elem = ET.Element("beam", number="1")
            elem.text = beam
            note.insert(next((i for i,e in enumerate(note) if e.tag in ("notations","lyric")), len(note)), elem)
        result.append(note)
    if index != len(pitched) or total != 4*divisions:
        return
    # Decline partial beams, e.g. when a path crosses a bar boundary.
    open_beam = False
    for note in result:
        mark = note.findtext("beam")
        if open_beam != (mark in ("continue", "end")):
            return
        open_beam = mark in ("begin", "continue")
    if open_beam:
        return
    if [(n.findtext("duration"), n.findtext("type")) for n in notes] == [
            (n.findtext("duration"), n.findtext("type")) for n in result]:
        return
    # A recovered rest breaks a tie in this single voice. Keep ties at
    # measure boundaries, where the partner may be in another system.
    previous = None
    for i, note in enumerate(result):
        if note.find("pitch") is None:
            continue
        if previous is not None and i > previous + 1:
            for endpoint, kind in ((result[previous], "start"), (note, "stop")):
                for parent, tag in [(endpoint, "tie")] + [
                        (n, "tied") for n in endpoint.findall("notations")]:
                    for tie in parent.findall(f"{tag}[@type='{kind}']"):
                        parent.remove(tie)
        previous = i
    offset = list(measure).index(notes[0])
    for n in notes + measure.findall("backup"):
        measure.remove(n)
    measure[offset:offset] = result
    if result[-1] in inserted:
        return result[-1]


def complete_tie(last, following):
    # Only for a newly recovered final pitch, backed by both a printed
    # and a playback tie stop on the very next note.
    if last is None or following.find("barline") is not None:
        return
    first = following.find("note")
    if (first is None or first.find("tie[@type='stop']") is None
            or first.find("notations/tied[@type='stop']") is None):
        return
    if any(last.findtext("pitch/"+k, "0") != first.findtext("pitch/"+k, "0")
           for k in ("step", "alter", "octave")):
        return
    last.insert(list(last).index(last.find("duration"))+1, ET.Element("tie", type="start"))
    ET.SubElement(ET.SubElement(last, "notations"), "tied", type="start")


def opening_repeat(row, measure):
    # A pair of repeat dots between the key signature and first note
    # can be misread as another flat at the start of a treble system.
    left, _, space, marks, _ = row
    if measure.find("barline[@location='left']") is not None:
        return
    first = min((x for c, x, _, _ in marks if c in "œ˙w‰ŒÓ∑"), default=left)
    dots = sorted((y, x) for c, x, y, h in marks
                  if c == "™" and 5 < (x-left)/space < 9 and x < first and .25 < h < .5)
    if len(dots) != 2:
        return
    (low, x), (high, other) = dots
    if 1.2 < low < 1.6 and abs(high-low-1) < .1 and abs(x-other) < .1*space:
        bar = ET.fromstring('<barline location="left"><bar-style>heavy-light</bar-style>'
                            '<repeat direction="forward"/></barline>')
        measure.insert(next((i for i, e in enumerate(measure) if e.tag != "print"), 0), bar)


def bar_regions(row, measures):
    left, right, space, marks, beams = row
    scale = (right-left)/sum(float(m.get("width")) for m in measures)
    for m in measures:
        end = left + scale*float(m.get("width"))
        local = [mark for mark in marks if left <= mark[1] < end]
        yield m, (left, end, space, local, beams)
        left = end


def refine_row(row, measures, part, meter, divisions):
    opening_repeat(row, measures[0])
    recovered = None
    for m, (_, _, space, local, beams) in bar_regions(row, measures):
        divisions = int(m.findtext("attributes/divisions", divisions))
        time = m.find("attributes/time")
        if time is not None:
            meter = (time.findtext("beats"), time.findtext("beat-type"))
        previous, recovered = recovered, None
        rest = m.find("attributes/measure-style/multiple-rest")
        if rest is not None and rest.text == "1" and m.find("note/rest") is not None:
            digits = [c for c,_,y,h in local if c.isdigit() and 4.3 < y < 6 and 1.7 < h < 2.5]
            if len(digits) == 1 and int(digits[0]) > 1 and len(m.findall("note")) == 1:
                rest.text = digits[0]
                for i in range(1, int(rest.text)):
                    extra = ET.Element("measure")
                    extra.append(copy.deepcopy(m.find("note")))
                    part.insert(list(part).index(m)+i, extra)
        elif meter == ("4","4") and divisions:
            recovered = rhythm(m, local, beams, space, divisions)
            if not any(m.find(tag) is not None for tag in ("backup", "forward", "note/chord")):
                complete_tie(previous, m)
    return meter, divisions


def clean_slurs(part):
    # Audiveris can connect unrelated beam fragments across many systems.
    active = {}
    last_rest = -1
    for i, m in enumerate(part.findall("measure")):
        if m.find("note/rest[@measure='yes']") is not None:
            last_rest = i
        for parent in m.findall("note/notations"):
            for slur in parent.findall("slur"):
                key = slur.get("number", "1")
                if slur.get("type") == "start":
                    if key in active:
                        _, old, start = active[key]
                        old.remove(start)
                    active[key] = i, parent, slur
                elif slur.get("type") == "stop":
                    pair = active.pop(key, None)
                    if pair is None or (i-pair[0] > 8 and pair[0] < last_rest):
                        parent.remove(slur)
                        if pair:
                            pair[1].remove(pair[2])
    for _, parent, start in active.values():
        parent.remove(start)
    for note in part.iter("note"):
        for notation in note.findall("notations"):
            if not len(notation):
                note.remove(notation)


def check_flats(rows, systems):
    # A repeat sign can be mistaken for an extra flat. Only correct the
    # specific one-vs-two ambiguity when every staff prints one B-flat.
    if len(rows) < 2 or systems[0][0].findtext("attributes/key/fifths") != "-1":
        return
    for (left, _, space, marks, _), measures in zip(rows, systems):
        flats = [(x, y, h) for c, x, y, h in marks if c == "b" and h > 2]
        if len(flats) != 1:
            return
        x, y, h = flats[0]
        if not (3 < (x-left)/space < 6 and 1 < y < 2 and h < 3):
            return
        if any(m.find(".//accidental") is not None for m in measures):
            return
        if any(m.find("attributes/key") is not None for m in measures[1:]):
            return
        if measures[0].findtext("attributes/key/fifths") not in (None, "-1", "-2"):
            return
    fifths = "-1"
    for measures in systems:
        key = measures[0].find("attributes/key/fifths")
        if key is not None:
            fifths = key.text
            key.text = "-1"
        if fifths == "-2":
            for m in measures:
                for pitch in m.iter("pitch"):
                    if pitch.findtext("step") == "E" and pitch.findtext("alter") == "-1":
                        pitch.remove(pitch.find("alter"))


def defects(root):
    """Count timing errors and broken ties in simple solo music."""
    if len(root.findall("part")) != 1 or any(s.text != "1" for s in root.iter("staves")):
        return None
    divisions = beats = unit = 0
    errors = 0
    pending = None
    for m in root.findall("part/measure"):
        divisions = int(m.findtext("attributes/divisions", divisions))
        time = m.find("attributes/time")
        if time is not None:
            if not all(time.findtext(k, "").isdigit() for k in ("beats", "beat-type")):
                return None
            beats, unit = int(time.findtext("beats")), int(time.findtext("beat-type"))
        notes = m.findall("note")
        if (len({n.findtext("voice", "1") for n in notes}) > 1
                or any(m.find(".//"+k) is not None for k in ("chord", "forward", "backup"))):
            return None
        if divisions and beats and unit and m.get("implicit") != "yes":
            duration = sum(int(n.findtext("duration", 0)) for n in notes)
            errors += duration * unit != divisions * beats * 4
        errors += m.findtext(".//multiple-rest") == "1"
        for n in notes:
            if n.find("grace") is not None:
                continue
            pitch = tuple(n.findtext("pitch/"+k, "0") for k in ("step", "alter", "octave"))
            stop = n.find("tie[@type='stop']") is not None
            errors += pending != (pitch if stop else None)
            pending = pitch if n.find("tie[@type='start']") is not None else None
    return errors + (pending is not None)


def score_systems(part):
    systems = []
    for m in part.findall("measure"):
        if not systems or m.find("print[@new-system='yes']") is not None or m.find("print[@new-page='yes']") is not None:
            systems.append([])
        # Audiveris omits widths on the hidden bars inside a multi-rest.
        if m.get("width"):
            systems[-1].append(m)
        elif m.find("note/pitch") is not None:
            return []
    return systems


def printed_events(row):
    """Read the printed sequence without using either scan's bar boundaries."""
    _, _, space, marks, beams = row
    events = []
    for c, x, y, h in sorted(marks, key=lambda mark: mark[1]):
        if c in "‰ŒÓ∑":
            events.append(("rest", ("eighth", "quarter", "half", "whole")["‰ŒÓ∑".index(c)]))
        elif c.isdigit() and 4.3 < y < 6 and 1.7 < h < 2.5:
            events.append(("bars", c))
        elif c in "œ˙w" and .75 < h < 1.35:
            kind = {"œ": "quarter", "˙": "half", "w": "whole"}[c]
            if c == "œ" and (any(a-.3*space <= x <= b+.3*space for a, b in beams)
                             or any(k == "J" and abs(u-x) < .3*space for k, u, _, _ in marks)):
                kind = "eighth"
            events.append((round(2*y+h), kind))
    return events


def scanned_events(measures):
    events = []
    for m in measures:
        count = m.findtext(".//multiple-rest")
        if count:
            events.append(("bars", count))
            continue
        for n in m.findall("note"):
            pitch = n.find("pitch")
            if pitch is None:
                events.append(("rest", n.findtext("type", "whole")))
            else:
                events.append((staff_position(pitch), n.findtext("type")))
    return events


def distance(expected, actual):
    # A missing note should count once, not shift every later comparison.
    previous = list(range(len(actual) + 1))
    for i, event in enumerate(expected, 1):
        current = [i]
        for j, candidate in enumerate(actual, 1):
            current.append(min(previous[j]+1, current[-1]+1,
                               previous[j-1] + (event != candidate)))
        previous = current
    return previous[-1]


def pdf_errors(root, rows):
    if not rows or len(root.findall("part")) != 1:
        return None
    part = root.find("part")
    if any(c.findtext("sign") != "G" or c.findtext("line") != "2" for c in part.iter("clef")):
        return None
    systems = score_systems(part)
    if len(systems) != len(rows):
        return None
    errors = 0
    for row, measures in zip(rows, systems):
        expected = printed_events(row)
        actual = scanned_events(measures)
        if not expected or max(len(actual), len(expected)) > 256:
            return None
        errors += distance(expected, actual)
    return errors


def better_scan(first, other, rows=None):
    # Reject truncated exports and scans that lose structural information.
    old, new = defects(first), defects(other)
    if old is None or new is None or new > old:
        return False
    before, after = pdf_errors(first, rows), pdf_errors(other, rows)
    if before is not None and (after is None or after > before):
        return False
    closer = before is not None and after < before
    if not closer and new == old:
        return False
    pitches = len(other.findall(".//pitch"))
    if pitches < len(first.findall(".//pitch")):
        if not closer or pitches < sum(isinstance(p, int) for row in rows for p, _ in printed_events(row)):
            return False
    for tag in ("measure", "sound[@tempo]"):
        if len(other.findall(".//"+tag)) < len(first.findall(".//"+tag)):
            return False
    for tag in ("repeat", "ending"):
        if [e.attrib for e in first.iter(tag)] != [e.attrib for e in other.iter(tag)]:
            return False
    rests = [r.text for r in first.iter("multiple-rest")]
    extra = [r.text for r in other.iter("multiple-rest")]
    return len(rests) == len(extra) and all(a == b or a == "1" for a, b in zip(rests, extra))


def refine(doc, root):
    if len(root.findall("part")) != 1 or any(s.text != "1" for s in root.iter("staves")):
        return
    part = root.find("part")
    clean_slurs(part)
    first = part.find("measure")
    text = doc[0].get_textpage().get_text_bounded()
    tempo = re.search(r"(?m)^\s*[q♩]\s*=\s*(\d{2,3})\b", text)
    if tempo and 20 <= int(tempo[1]) <= 300 and first.find(".//sound[@tempo]") is None and first.find(".//metronome") is None:
        direction = ET.fromstring(f'''<direction placement="above"><direction-type><metronome>
          <beat-unit>quarter</beat-unit><per-minute>{tempo[1]}</per-minute>
          </metronome></direction-type><sound tempo="{tempo[1]}"/></direction>''')
        # Verovio discards directions inside a multi-rest. A measure-level
        # sound survives that import and sets the tempo before the count-in.
        offset = list(first).index(first.find("note"))
        if first.find(".//multiple-rest") is not None:
            sound = direction.find("sound")
            direction.remove(sound)
            first.insert(offset, sound)
            offset += 1
        first.insert(offset, direction)
    rows, _ = read_print(doc, part)
    systems = score_systems(part)
    if len(rows) != len(systems) or not all(systems):
        return rows
    if any(c.findtext("sign") != "G" or c.findtext("line") != "2" for c in part.iter("clef")):
        return rows
    check_flats(rows, systems)
    meter, divisions = None, 0
    before = len(part)
    for row, measures in zip(rows, systems):
        meter, divisions = refine_row(row, measures, part, meter, divisions)
    clean_slurs(part)
    if len(part) != before and first.get("number") == "1":
        for i, m in enumerate(part.findall("measure"), 1):
            m.set("number", str(i))
    return rows


def bars(part):
    """Carry inherited MusicXML timing and key through bar boundaries."""
    divisions = beats = unit = 0
    key = "0"
    for m in part.findall("measure"):
        for attrs in m.findall("attributes"):
            divisions = int(attrs.findtext("divisions", divisions))
            key = attrs.findtext("key/fifths", key)
            beats = int(attrs.findtext("time/beats", beats))
            unit = int(attrs.findtext("time/beat-type", unit))
        yield m, divisions, (beats, unit, key)


def pitch_id(note):
    if note.find("rest") is not None:
        return "rest"
    return tuple(note.findtext("pitch/"+k, "0") for k in ("step", "alter", "octave"))


def printed_bars(part, rows, alternatives, measured):
    """Match glyphs to Audiveris systems, even when homr wraps lines differently."""
    if not rows or any(c.findtext("sign") != "G" or c.findtext("line") != "2"
                       for c in part.iter("clef")):
        return {}
    systems = score_systems(part)
    if len(systems) != len(rows):
        return {}
    result = {}
    for row, measures in zip(rows, systems):
        if measured:
            for m, region in bar_regions(row, measures):
                result[m] = printed_events(region)
            continue
        events = printed_events(row)
        if not events or len(events) > 256:
            continue
        counts = [len(scanned_events([m])) for m in measures]
        if sum(counts) != len(events):
            # A missing event shifts subsequent offsets. Only realign when
            # homr accounts for the complete printed system in order.
            candidate = [alternatives[m] for m in measures]
            if scanned_events(candidate) != events:
                continue
            counts = [len(scanned_events([m])) for m in candidate]
        start = 0
        for m, count in zip(measures, counts):
            result[m] = events[start:start+count]
            start += count
    return result


def plain_duration(note, duration, divisions):
    units = {"whole": 1, "half": 2, "quarter": 4, "eighth": 8, "16th": 16, "32nd": 32}
    unit = units.get(note.findtext("type"))
    dots = len(note.findall("dot"))
    return (unit and dots <= 2 and
            duration * unit * (1 << dots) == 4 * divisions * ((2 << dots) - 1))


def insert_missing(m, notes, candidates, old, new, durations, divisions, key, confirmed):
    # The insertion must be uniquely placed between two agreeing events.
    gaps = [i for i in range(1, len(new)-1) if old == new[:i] + new[i+1:]]
    if len(gaps) != 1:
        return
    i = gaps[0]
    donor = candidates[i]
    if new[i] != "rest" and (not confirmed or key != "0" or donor.find("pitch/alter") is not None):
        return
    if (not plain_duration(donor, durations[i], divisions)
            or [int(n.findtext("duration")) for n in notes] != durations[:i]+durations[i+1:]
            or any(n.find("tie") is not None or n.find("beam") is not None for n in notes[i-1:i+1])
            or any(c.tag not in ("pitch", "rest", "duration", "voice", "type", "dot", "staff") for c in donor)):
        return
    note = copy.deepcopy(donor)
    note.find("duration").text = str(durations[i])
    if note.find("voice") is not None:
        note.find("voice").text = notes[i].findtext("voice", "1")
    m.insert(list(m).index(notes[i]), note)


def reconcile_bar(m, other, divisions, other_divisions, meter, printed):
    """Borrow only supported corrections, retaining the original notation."""
    beats, unit, key = meter
    if min(beats, unit, divisions, other_divisions) <= 0:
        return
    for bar in (m, other):
        if (bar.get("implicit") == "yes" or bar.find(".//multiple-rest") is not None
                or any(bar.find(tag) is not None for tag in ("backup", "forward", "note/chord"))
                or len({n.findtext("voice", "1") for n in bar.findall("note")}) > 1
                or any(bar.find("note/"+tag) is not None for tag in
                       ("grace", "time-modification", "unpitched", "cue"))):
            return
    notes, candidates = m.findall("note"), other.findall("note")
    if not notes or not candidates or max(len(notes), len(candidates)) > 128:
        return
    expected = 4 * beats * divisions
    durations = [int(n.findtext("duration", 0)) * divisions for n in candidates]
    if any(d <= 0 or d % other_divisions for d in durations):
        return
    durations = [d // other_divisions for d in durations]
    if sum(durations) * unit != expected:
        return
    old = [pitch_id(n) for n in notes]
    new = [pitch_id(n) for n in candidates]
    total = sum(int(n.findtext("duration", 0)) for n in notes)
    if len(candidates) == len(notes) + 1 and total * unit < expected:
        confirmed = printed == scanned_events([other])
        if printed is None or confirmed:
            insert_missing(m, notes, candidates, old, new, durations, divisions, key, confirmed)
        return
    if len(notes) != len(candidates):
        return
    if old != new:
        # Staff positions do not validate accidentals. Only change a plain
        # natural pitch when homr and the printed glyph agree on its position.
        if (not printed or key != "0" or total * unit != expected
                or [int(n.findtext("duration")) for n in notes] != durations
                or any(n.find("accidental") is not None or n.find("pitch/alter") is not None
                       for n in notes + candidates)):
            return
        for a, b, event, candidate_event in zip(notes, candidates, printed, scanned_events([other])):
            if (pitch_id(a) == pitch_id(b) or event != candidate_event
                    or a.findtext("type") != b.findtext("type")
                    or any(n.find("pitch") is None or n.find("tie") is not None
                           or n.find("notations/tied") is not None for n in (a, b))):
                continue
            for tag in ("pitch/step", "pitch/octave"):
                a.find(tag).text = b.findtext(tag)
        return
    if total * unit == expected or (old == ["rest"]):
        return
    if printed is not None and scanned_events([other]) != printed:
        return
    # Change only the rhythmic fields. Preserve lyrics, ties, slurs and layout.
    changes = []
    for a, b, d in zip(notes, candidates, durations):
        if int(a.findtext("duration")) == d:
            continue
        kind = b.findtext("type")
        if (a.find("type") is None or not plain_duration(b, d, divisions)
                or len(a.findall("dot")) != len(b.findall("dot"))
                or a.find("beam") is not None or b.find("beam") is not None):
            return
        changes.append((a, d, kind))
    for note, duration, kind in changes:
        note.find("duration").text = str(duration)
        note.find("type").text = kind


def combine(first, other, rows=None, measured=False):
    """Keep ambiguous or complex passages intact instead of splicing voices."""
    if any(len(root.findall("part")) != 1 or any(n.text != "1" for n in root.iter("staves"))
           for root in (first, other)):
        return
    part = first.find("part")
    left, right = list(bars(part)), list(bars(other.find("part")))
    if len(left) != len(right):
        return
    alternatives = {a[0]: b[0] for a, b in zip(left, right)}
    printed = printed_bars(part, rows, alternatives, measured)
    for (m, div, meter), (candidate, other_div, other_meter) in zip(left, right):
        if meter == other_meter and m.get("number") == candidate.get("number"):
            reconcile_bar(m, candidate, div, other_div, meter, printed.get(m))


if __name__ == "__main__":
    tree = ET.parse(sys.argv[2])
    output = Path(sys.argv[3])
    baseline = output.with_name("baseline")
    if "--combine" in sys.argv[4:] or "--layout" in sys.argv[4:]:
        root = tree.getroot()
        original = ET.tostring(root)
        rows, measured = [], False
        if pdfium and len(root.findall("part")) == 1 and all(n.text == "1" for n in root.iter("staves")):
            with pdfium.PdfDocument(sys.argv[1]) as doc:
                rows, measured = read_print(doc, root.find("part"))
        if "--combine" in sys.argv[4:]:
            combine(root, ET.parse(baseline).getroot(), rows, measured)
        if original == ET.tostring(tree.getroot()):
            output.write_bytes(Path(sys.argv[2]).read_bytes())
            sys.exit(0)
    else:
        with pdfium.PdfDocument(sys.argv[1]) as doc:
            rows = refine(doc, tree.getroot())
    if "--check" in sys.argv[4:] and baseline.exists():
        if not better_scan(ET.parse(baseline).getroot(), tree.getroot(), rows):
            sys.exit(0)
    elif "--check" in sys.argv[4:]:
        errors = defects(tree.getroot())
        if errors is not None and (errors or pdf_errors(tree.getroot(), rows)):
            output.with_name("retry").touch()
    ET.indent(tree)
    tree.write(sys.argv[3], encoding="utf-8", xml_declaration=True)
