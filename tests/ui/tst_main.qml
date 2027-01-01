// The interface as the tablet draws it, with the screens the app made (`screens.jsonl`, one in
// each line: `aperio --json`). Leaves a picture of each page in `pictures/`.

import QtQuick
import QtTest
import "../../ui"

Item {
    id: tablet
    width: 954
    height: 1696

    Main {
        id: main
        anchors.fill: parent
    }

    Component {
        id: launcher
        Main {
        }
    }

    TestCase {
        name: "Main"
        when: windowShown

        // Each size there is, and how large the app has it drawn there (`src/device.rs`).
        readonly property var tablets: [
            { name: "move", across: 954, down: 1696, scale: 1 },
            { name: "10", across: 1404, down: 1872, scale: 226 / 267 },
            { name: "pro", across: 1620, down: 2160, scale: 229 / 267 }
        ]
        property var held: tablets[0]

        function turnTablet(isWide) {
            tablet.width = isWide ? held.down : held.across;
            tablet.height = isWide ? held.across : held.down;
            wait(50);
        }

        function take(tablet) {
            held = tablet;
            turnTablet(false);
        }

        function cleanup() {
            if (held !== tablets[0] || tablet.width !== 954 || tablet.height !== 1696)
                take(tablets[0]);
        }

        function loader() {
            return find(main, item => item.applicationID !== undefined);
        }

        function find(item, is) {
            if (is(item))
                return item;
            for (const child of item.children) {
                const found = find(child, is);
                if (found)
                    return found;
            }
            return null;
        }

        function textItem(text) {
            return find(main, item => item.text === text && item.font !== undefined);
        }

        // Each rectangle thinner than a pixel of the display, which draws none of some of them.
        function thinLines() {
            const thin = [];
            find(main, item => {
                const isFilled = item.border !== undefined && item.radius !== undefined && item.color.a > 0;
                if (isFilled && item.visible && item.width > 0 && item.height > 0) {
                    const [from, right, below] = [[0, 0], [1, 0], [0, 1]].map(at => item.mapToItem(main, at[0], at[1]));
                    const wide = item.width * Math.hypot(right.x - from.x, right.y - from.y);
                    const high = item.height * Math.hypot(below.x - from.x, below.y - from.y);
                    if (Math.min(wide, high) < 0.999)
                        thin.push(wide.toFixed(2) + " by " + high.toFixed(2));
                }
                return false;
            });
            return thin;
        }

        function say(screen) {
            const whole = JSON.stringify(Object.assign({ scale: held.scale }, screen));
            const half = Math.floor(whole.length / 2);
            loader().messageReceived(2, whole.slice(0, half));
            loader().messageReceived(1, whole.slice(half));
            // Laying out in pages comes after.
            wait(50);
        }

        function read(url) {
            const request = new XMLHttpRequest();
            request.open("GET", url, false);
            request.send();
            return request.responseText;
        }

        function entry(title) {
            return {
                kind: "entry", from: "09:00", title: title, detail: ["Work", "Room 1"],
                is_pressed: false, is_off: false, depth: 0
            };
        }

        function lastSent() {
            const sent = loader().sent;
            return sent[sent.length - 1].contents;
        }

        function test_the_app_names_the_folder_its_interface_is_in() {
            const other = createTemporaryObject(launcher, tablet);
            const link = find(other, item => item.applicationID !== undefined);
            link.messageReceived(1, JSON.stringify({ name: "a", title: "Elsewhere", ui: "ui", body: [] }));
            verify(find(other, item => item.text === "Elsewhere"));
            // What is tapped there goes back the same way.
            link.messageReceived(1, JSON.stringify({ name: "a", title: "Here", ui: "ui", action: { text: "Go", act: { do: "save" } }, body: [] }));
            const count = link.sent.length;
            wait(50);
            mouseClick(find(other, item => item.text === "Go"));
            compare(link.sent.length, count + 1);
        }

        function row(text) {
            return { kind: "row", text: text, act: { do: "take_zone", zone: text } };
        }

        // First, as nothing was said yet.
        function test_1_says_that_it_is_there_until_it_is_heard() {
            tryVerify(() => loader().sent.length > 1);
            compare(typeof lastSent().hello.language, "string");
            say({ name: "a", title: "Title", body: [] });
            const count = loader().sent.length;
            wait(700);
            compare(loader().sent.length, count);
            verify(textItem("Title"));
        }

        function test_a_tap_sends_what_the_screen_said() {
            const button = { kind: "button", text: "Do it", act: { do: "change_zone" } };
            say({ name: "b", title: "B", body: [row("One"), row("Two"), button] });
            mouseClick(textItem("Two"));
            compare(lastSent().tapped.act, { do: "take_zone", zone: "Two" });
            mouseClick(textItem("Do it"));
            compare(lastSent().tapped.act, { do: "change_zone" });
        }

        function test_what_is_typed_goes_along() {
            const field = { kind: "field", id: "city", label: "City", value: "", input: "text", act: { do: "find_zone" } };
            say({ name: "c", title: "C", body: [field, row("One")] });
            const input = () => find(main, item => item.acceptableInput !== undefined);
            mouseClick(input());
            verify(input().activeFocus);
            keyClick("b");
            keyClick("e");
            // Something else changed meanwhile: what was typed is still there, and goes on.
            say({ name: "c", title: "C", body: [field, row("Two")] });
            compare(input().text, "be");
            verify(input().activeFocus);
            keyClick("r");
            keyClick(Qt.Key_Return);
            compare(lastSent(), { tapped: { act: { do: "find_zone" }, typed: { city: "ber" } } });
            // The app made something else of it.
            say({ name: "c", title: "C", body: [Object.assign({}, field, { value: "Berlin" })] });
            compare(input().text, "Berlin");
            // What was typed into a field that is gone is gone with it.
            mouseClick(input());
            keyClick("x");
            say({ name: "c", title: "C", body: [row("Three")] });
            mouseClick(textItem("Three"));
            compare(lastSent().tapped.typed, {});
            // Another screen begins anew.
            say({ name: "d", title: "D", body: [field] });
            compare(input().text, "");
        }

        function test_a_form_with_everything() {
            const act = name => ({ do: "take_zone", zone: name });
            const field = (id, input) => ({
                kind: "field", id: id, label: id, hint: "About " + id, value: "", input: input
            });
            const option = (text, taken) => ({ text: text, taken: taken, act: act(text) });
            const button = { kind: "button", text: "Go", act: act("Go") };
            const screen = {
                name: "g", title: "G", back: { text: "Back", act: { do: "back" } },
                body: [
                    { kind: "choice", label: "Which", several: false, options: [option("One", false), option("Two", true)] },
                    { kind: "switch", text: "On", on: true, act: act("Off") },
                    field("name", "text"), field("password", "secret"), field("port", "number"), button
                ],
                notice: "It did not work"
            };
            say(screen);
            for (const [text, sent] of [["One", act("One")], ["On", act("Off")]]) {
                mouseClick(textItem(text));
                compare(lastSent().tapped.act, sent);
            }
            // The arrow before the title.
            mouseClick(find(main, item => item.to !== undefined && item.to.text === "Back"));
            compare(lastSent().tapped.act, { do: "back" });
            verify(textItem("It did not work"));
            const inputs = [];
            find(main, item => {
                if (item.acceptableInput !== undefined)
                    inputs.push(item);
                return false;
            });
            compare(inputs.length, 3);
            mouseClick(inputs[1]);
            keyClick("x");
            compare(inputs[1].displayText.length, 1);
            verify(inputs[1].displayText !== "x");
            // Done there only puts the keyboard away.
            const count = loader().sent.length;
            keyClick(Qt.Key_Return);
            compare(loader().sent.length, count);
            verify(!inputs[1].activeFocus);
            mouseClick(textItem("Go"));
            compare(lastSent(), { tapped: { act: act("Go"), typed: { password: "x" } } });
            // A screen without a way back, and with nothing to say, has room for more.
            const body = find(main, item => item.pageCount !== undefined);
            const height = body.height;
            say({ name: "h", title: "H", body: [] });
            verify(body.height > height);
        }

        function test_the_field_in_use_stays_in_sight() {
            const rows = Array.from({ length: 16 }, (_, n) => row("Row " + n));
            const field = { kind: "field", id: "last", label: "Last", value: "", input: "text" };
            say({ name: "i", title: "I", body: [...rows, field, row("After")] });
            const body = find(main, item => item.pageCount !== undefined);
            const input = find(main, item => item.acceptableInput !== undefined);
            const seen = find(body, item => item.clip);
            while (input.mapToItem(body, 0, 0).y + input.height > seen.height)
                body.turn(1);
            mouseClick(input);
            // As if the keyboard came.
            tablet.height = 900;
            wait(50);
            const top = input.mapToItem(body, 0, 0).y;
            verify(top >= 0 && top + input.height <= body.height);
            tablet.height = 1696;
        }

        function test_the_page_of_a_field_is_there_when_the_keyboard_is_gone() {
            const rows = (from, count) => Array.from({ length: count }, (_, n) => row("Row " + (from + n)));
            const field = { kind: "field", id: "mid", label: "Mid", value: "", input: "text" };
            const screen = { name: "k", title: "K", body: [...rows(0, 14), field, ...rows(14, 26)] };
            say(screen);
            const body = find(main, item => item.pageCount !== undefined);
            const input = find(main, item => item.acceptableInput !== undefined);
            compare(body.page, 0);
            mouseClick(input);
            tablet.height = 900;
            wait(50);
            // What is a later page beside the keyboard is the first one without it.
            verify(body.page > 0);
            input.accepted();
            tablet.height = 1696;
            wait(50);
            compare(body.page, 0);
            // Where one has turned to is where one stays.
            body.turn(1);
            say(screen);
            compare(body.page, 1);
        }

        function test_a_form_whose_text_got_shorter_is_on_one_page() {
            const rows = Array.from({ length: 20 }, (_, n) => row("Row " + n));
            const form = value => ({ name: "g", title: "G", body: [{ kind: "field", id: "about", label: "About", value: value, input: "long" }, ...rows] });
            say(form(Array.from({ length: 40 }, () => "Line").join("\n")));
            const body = find(main, item => item.pageCount !== undefined);
            compare(body.size, 1);
            verify(body.pageCount > 1);
            const area = find(main, item => item.contentHeight !== undefined && item.wrapMode === TextEdit.Wrap && item.cursorPosition !== undefined && item.visible);
            mouseClick(area, area.width - 10, 10);
            keyClick(Qt.Key_A, Qt.ControlModifier);
            keyClick(Qt.Key_Delete);
            compare(area.text, "");
            // What stands below moves up first.
            wait(50);
            mouseClick(textItem("Row 3"));
            compare(lastSent().tapped.act.zone, "Row 3");
            say(form(""));
            verify(body.size < 1);
            compare(body.pageCount, 1);
        }

        function test_a_long_list_is_in_pages_and_no_line_is_cut() {
            const names = Array.from({ length: 40 }, (_, n) => "Row " + n);
            say({ name: "e", title: "E", body: names.map(row) });
            const body = find(main, item => item.pageCount !== undefined);
            verify(body.pageCount > 1);
            const seen = [];
            for (let page = 0; page < body.pageCount; page++) {
                for (const name of names) {
                    const line = textItem(name).parent;
                    const top = line.mapToItem(body, 0, 0).y;
                    if (top >= 0 && top + line.height <= body.height)
                        seen.push(name);
                }
                body.turn(1);
            }
            compare(seen, names);
            compare(body.page, body.pageCount - 1);
            // The same screen drawn anew stays on its page, another one starts at the top.
            say({ name: "e", title: "E", body: names.map(row) });
            compare(body.page, body.pageCount - 1);
            say({ name: "f", title: "F", body: names.map(row) });
            compare(body.page, 0);
            mouseClick(main, main.width * 5 / 6, main.height - 60);
            compare(body.page, 1);
            mouseDrag(body, body.width / 2, 200, 0, 300);
            compare(body.page, 0);
        }

        function test_a_little_too_much_is_drawn_smaller_and_stays_on_one_page() {
            const rows = count => Array.from({ length: count }, (_, n) => row("Row " + n));
            const body = find(main, item => item.pageCount !== undefined);
            const isWhole = count => {
                const last = textItem("Row " + (count - 1)).parent;
                return last.mapToItem(body, 0, last.height).y <= body.height + 1;
            };
            say({ name: "u", title: "U", body: rows(20) });
            compare(body.size, 1);
            compare(body.pageCount, 1);
            say({ name: "v", title: "V", body: rows(24) });
            verify(body.size < 1);
            compare(body.pageCount, 1);
            verify(isWhole(24));
            const size = body.size;
            // One less does not make all of it larger: it is still the same screen.
            say({ name: "v", title: "V", body: rows(20) });
            compare(body.size, size);
            // A few more are a little smaller.
            say({ name: "v", title: "V", body: rows(25) });
            verify(body.size < size);
            compare(body.pageCount, 1);
            verify(isWhole(25));
            // A tap still finds what is seen.
            mouseClick(textItem("Row 24"));
            compare(lastSent().tapped.act, { do: "take_zone", zone: "Row 24" });
            // What fills pages anyway is as large as ever, and so is the next screen.
            say({ name: "v", title: "V", body: rows(60) });
            compare(body.size, 1);
            verify(body.pageCount > 1);
            say({ name: "w", title: "W", body: rows(24) });
            verify(body.size < 1);
            // Not every screen can be told by its height: these lines do not become fewer. It is tried
            // once, and not again with each change.
            say({ name: "x1", title: "X", body: rows(30) });
            compare(body.size, 1);
            verify(body.pageCount > 1);
            const sizes = [];
            const note = () => sizes.push(body.size);
            body.sizeChanged.connect(note);
            say({ name: "x1", title: "X", body: rows(29) });
            body.sizeChanged.disconnect(note);
            compare(sizes.length, 0);
            // The arrows that turned the pages take no room from what comes after them.
            say({ name: "x2", title: "X", body: rows(24) });
            compare(body.pageCount, 1);
            say({ name: "x", title: "X", body: rows(2) });
            compare(body.size, 1);
            verify(!body.isNew);
        }

        function test_what_others_wrote_is_only_text() {
            const title = "<b>Bold</b> <img src='https://example.com/a.png'>";
            const placed = { top: 0, height: 0.5, column: 0, columns: 1, entry: entry(title) };
            const day = { text: "Mo 1", is_today: true, act: { do: "open_menu" }, above: [entry(title)], within: [placed], below: [] };
            say({ name: "y", title: title, body: [entry(title), row(title), { kind: "text", text: title }] });
            say({ name: "z", title: title, body: [{ kind: "hours", hours: [], days: [day] }], notice: title });
            const check = item => {
                if (item.text !== undefined && item.textFormat !== undefined && item.text.indexOf("<b>") >= 0)
                    compare(item.textFormat, item.cursorPosition === undefined ? Text.PlainText : TextEdit.PlainText);
                Array.from(item.children).forEach(check);
            };
            check(main);
        }

        function hours() {
            const placed = (title, more) => Object.assign(
                { top: 0.2, height: 0.1, column: 0, columns: 1 }, more, { entry: Object.assign(entry(title), { act: { do: "open_event", id: title } }) }
            );
            const day = (n, more) => Object.assign({
                text: "Day " + n, is_today: n === 3, act: { do: "show", view: "day", day: String(n) },
                above: [], within: [], below: []
            }, more);
            const free = Object.assign(entry("Free"), { from: undefined });
            const days = Array.from({ length: 7 }, (_, n) => day(n, n === 3 ? {
                above: [free], within: [placed("Early"), placed("Left", { top: 0.5, columns: 2 }), placed("Right", { top: 0.5, column: 1, columns: 2 })],
                below: [entry("Late")]
            } : {}));
            const bar = [[{ text: "Day", act: { do: "open_menu" }, taken: false }]];
            const action = { text: "New", icon: "new", act: { do: "new_event", day: null }, taken: false };
            say({
                name: "hours", title: "A week", bar: bar, action: action,
                body: [{ kind: "hours", hours: [{ text: "07:00", at: 0 }, { text: "22:00", at: 1 }], days: days }]
            });
        }

        function test_a_week_has_its_hours_below_each_other() {
            hours();
            const body = find(main, item => item.pageCount !== undefined);
            compare(body.pageCount, 1);
            compare(body.size, 1);
            const chip = title => find(main, item => item.saysWhen !== undefined && item.entry.title === title);
            const place = item => item.mapToItem(body, 0, 0);
            const hour = text => place(textItem(text).parent).y;
            verify(place(chip("Free")).y < hour("07:00"));
            verify(place(chip("Late")).y > hour("22:00"));
            const span = hour("22:00") - hour("07:00");
            verify(span > 1000);
            fuzzyCompare(place(chip("Early")).y, hour("07:00") + 0.2 * span, 1);
            fuzzyCompare(chip("Early").height, 0.1 * span, 2);
            compare(place(chip("Left")).y, place(chip("Right")).y);
            fuzzyCompare(place(chip("Left")).x + chip("Left").width, place(chip("Right")).x, 1);
            const name = place(textItem("Day 3").parent);
            verify(name.x <= place(chip("Early")).x && place(chip("Right")).x + chip("Right").width <= name.x + textItem("Day 3").parent.width + 1);
            mouseClick(chip("Right"));
            compare(lastSent().tapped.act, { do: "open_event", id: "Right" });
            mouseClick(textItem("Day 5"));
            compare(lastSent().tapped.act, { do: "show", view: "day", day: "5" });
        }

        function test_a_day_with_much_above_its_hours_keeps_them() {
            const many = Array.from({ length: 40 }, (_, n) => Object.assign(entry("Task " + n), { from: undefined }));
            const placed = { top: 0.5, height: 0.1, column: 0, columns: 1, entry: entry("Noon") };
            const day = { text: "Mo 1", is_today: false, act: { do: "open_menu" }, above: many, within: [placed], below: [] };
            say({ name: "full", title: "Full", body: [{ kind: "hours", hours: [{ text: "07:00", at: 0 }], days: [day] }] });
            const chip = title => find(main, item => item.saysWhen !== undefined && item.entry.title === title);
            verify(chip("Noon").height > 50);
            const body = find(main, item => item.pageCount !== undefined);
            verify(chip("Noon").mapToItem(body, 0, 0).y > chip("Task 39").mapToItem(body, 0, 0).y);
        }

        function test_it_is_laid_out_anew_as_the_tablet_is_turned() {
            hours();
            const chip = () => find(main, item => item.saysWhen !== undefined && item.entry.title === "Early");
            const body = find(main, item => item.pageCount !== undefined);
            const height = item => item.mapToItem(main, 0, item.height / 2).y;
            const width = chip().width;
            verify(height(textItem("Day")) > height(textItem("A week")) + 50);
            turnTablet(true);
            verify(body.width > 1500 && body.height > 700);
            compare(body.pageCount, 1);
            verify(chip().width > 1.5 * width);
            // The bar stands beside the title: there is little room above each other.
            fuzzyCompare(height(textItem("Day")), height(textItem("A week")), 10);
            mouseClick(chip());
            compare(lastSent().tapped.act, { do: "open_event", id: "Early" });
            turnTablet(false);
            compare(body.width, main.width - 64);
            compare(chip().width, width);
            // What fits upright needs pages or a smaller size sideways, and is as it was afterwards.
            say({ name: "t", title: "T", body: Array.from({ length: 14 }, (_, n) => row("Row " + n)) });
            compare(body.size, 1);
            turnTablet(true);
            verify(body.size < 1 || body.pageCount > 1);
            turnTablet(false);
            compare(body.size, 1);
            compare(body.pageCount, 1);
        }

        function test_what_is_said_on_a_later_page_leaves_it_there() {
            const screen = { name: "j", title: "J", body: Array.from({ length: 40 }, (_, n) => row("Row " + n)) };
            say(screen);
            const body = find(main, item => item.pageCount !== undefined);
            const count = body.pageCount;
            body.turn(1);
            say(Object.assign({ notice: "It did not work" }, screen));
            verify(body.pageCount >= count);
            compare(body.page, 1);
        }

        function test_nothing_of_the_next_page_is_seen() {
            const much = { kind: "text", text: "A long text. ".repeat(60) };
            say({ name: "k", title: "K", body: Array.from({ length: 6 }, () => much) });
            const body = find(main, item => item.pageCount !== undefined);
            verify(body.pageCount > 1);
            const seen = find(body, item => item.clip);
            compare(seen.height, body.begins[1]);
            verify(seen.height < body.height);
        }

        function test_the_bar_and_the_headings_lead_elsewhere() {
            const show = view => ({ do: "show", view: view, day: null });
            const tab = (text, act, icon) => ({ text: text, act: act, taken: text === "Day", icon: icon });
            const bar = [tab("Previous", show("day"), "back"), tab("Day", show("day")), tab("Week", show("week"))];
            const heading = { kind: "heading", text: "Monday", act: show("day"), depth: 0 };
            const plain = { kind: "heading", text: "Tasks", depth: 0 };
            say({ name: "l", title: "L", bar: [bar.slice(0, 1), bar.slice(1)], body: [heading, plain] });
            const count = loader().sent.length;
            mouseClick(textItem("Tasks"));
            compare(loader().sent.length, count);
            mouseClick(textItem("Week"));
            compare(lastSent().tapped.act, show("week"));
            mouseClick(textItem("Monday"));
            compare(lastSent().tapped.act, show("day"));
            // The arrow stands for its text.
            verify(!textItem("Previous").visible);
            mouseClick(textItem("Previous").parent);
            compare(loader().sent.length, count + 3);
        }

        function test_a_heading_goes_with_what_it_names() {
            const heading = (text, depth) => ({ kind: "heading", text: text, depth: depth });
            const body = [];
            for (let n = 0; n < 20; n++)
                body.push(heading("Group " + n, 0), heading("Heading " + n, 1), entry("Entry " + n));
            say({ name: "m", title: "M", body: body });
            const pages = find(main, item => item.pageCount !== undefined);
            verify(pages.pageCount > 1);
            const top = text => textItem(text).mapToItem(pages, 0, 0).y;
            const isSeen = text => top(text) >= 0 && top(text) < find(pages, item => item.clip).height;
            for (let page = 0; page < pages.pageCount; page++) {
                for (let n = 0; n < 20; n++) {
                    compare(isSeen("Group " + n), isSeen("Entry " + n));
                    compare(isSeen("Heading " + n), isSeen("Entry " + n));
                }
                pages.turn(1);
            }
        }

        function test_the_box_of_a_task_is_tapped_and_nothing_else_of_it() {
            const task = (title, more) => Object.assign(entry(title), { state: "open" }, more);
            const press = { do: "press", task: "t" };
            const fold = { do: "fold", group: "done" };
            const done = { kind: "heading", text: "Done", depth: 0, folded: true, act: fold };
            say({ name: "n", title: "N", body: [
                task("Mine", { press: press }), task("Another's", {}),
                task("Under way", { press: press, is_pressed: true, depth: 1, from: undefined }), done
            ] });
            const box = title => find(textItem(title).parent.parent, item => item.progress !== undefined);
            const count = loader().sent.length;
            mouseClick(textItem("Mine"));
            mouseClick(box("Another's"));
            compare(loader().sent.length, count);
            mouseClick(box("Mine"));
            compare(lastSent().tapped.act, press);
            mouseClick(textItem("Done"));
            compare(lastSent().tapped.act, fold);
            compare(box("Under way").progress, "pressed");
            const left = title => textItem(title).mapToItem(main, 0, 0).x;
            compare(left("Under way"), left("Mine") - 148 + 36);
        }

        function test_the_rest_of_a_task_opens_it() {
            const open = { do: "open_task", task: "t" };
            const press = { do: "press", task: "t" };
            const task = Object.assign(entry("Mine"), { state: "open", press: press, act: open });
            const save = { text: "Save", act: { do: "save" }, taken: false };
            say({ name: "o", title: "O", action: save, body: [task] });
            const count = loader().sent.length;
            mouseClick(textItem("Mine"));
            compare(lastSent().tapped.act, open);
            mouseClick(find(main, item => item.progress === "open"));
            compare(lastSent().tapped.act, press);
            mouseClick(textItem("Save"));
            compare(lastSent().tapped.act, { do: "save" });
            // One tap does one thing.
            compare(loader().sent.length, count + 3);
        }

        function test_values_are_chosen_elsewhere_and_days_by_their_place() {
            const act = name => ({ do: "take", field: "day", value: name });
            const cell = (text, more) => Object.assign(
                { text: text, taken: false, is_today: false, is_faint: false }, more
            );
            const days = Array.from({ length: 14 }, (_, n) => cell("d" + n, { act: act(n) }));
            say({ name: "p", title: "P", body: [
                { kind: "line", label: "List", value: "Home", act: { do: "choose", field: "list" } },
                { kind: "line", label: "Fixed", value: "Stays", hint: "It cannot move" },
                { kind: "grid", label: "June", columns: 7, cells: [...days.slice(0, 7).map(day => cell("h" + day.text)), ...days] }
            ] });
            const count = loader().sent.length;
            mouseClick(textItem("Stays"));
            mouseClick(textItem("hd3"));
            compare(loader().sent.length, count);
            verify(textItem("It cannot move"));
            mouseClick(textItem("Home"));
            compare(lastSent().tapped.act, { do: "choose", field: "list" });
            mouseClick(textItem("d9"));
            compare(lastSent().tapped.act, act(9));
            const place = text => textItem(text).parent.mapToItem(main, 0, 0);
            compare(place("d9").x, place("hd2").x);
            verify(place("d9").y > place("d2").y);
        }

        function test_options_stand_beside_each_other() {
            const act = name => ({ do: "take_zone", zone: name });
            const option = (text, more) => Object.assign({ text: text, taken: false, act: act(text) }, more);
            const colours = [option("Red", { color: "#c0392b", taken: true }), option("Blue", { color: "#1f5fbf" })];
            const days = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"].map(day => option(day, { taken: day !== "Di" }));
            say({ name: "q", title: "Q", body: [
                { kind: "choice", label: "Colour", several: false, options: colours },
                { kind: "choice", label: "Days", several: true, options: days }
            ] });
            const top = text => textItem(text).mapToItem(main, 0, 0).y;
            compare(top("Red"), top("Blue"));
            verify(top("Mo") > top("Red"));
            verify(textItem("Red").font.bold);
            // A whole week in one line, however many of its days are taken.
            compare(top("Mo"), top("So"));
            verify(!textItem("Mo").font.bold);
            mouseClick(textItem("Di"));
            compare(lastSent().tapped.act, act("Di"));
        }

        function test_a_long_text_has_lines() {
            const field = { kind: "field", id: "about", label: "About", value: "One", input: "long" };
            const button = { kind: "button", text: "Go", act: { do: "save" } };
            const adding = { kind: "field", id: "more", label: "More", value: "", input: "text", act: { do: "add" }, button: "Add" };
            say({ name: "add", title: "Adding", body: [adding] });
            mouseClick(find(main, item => item.acceptableInput !== undefined));
            keyClick("a");
            mouseClick(textItem("Add").parent);
            compare(lastSent().tapped, { act: { do: "add" }, typed: { more: "a" } });
            say({ name: "r", title: "R", body: [field, button] });
            const area = find(main, item => item.contentHeight !== undefined && item.wrapMode === TextEdit.Wrap && item.cursorPosition !== undefined && item.visible);
            compare(area.text, "One");
            mouseClick(area, area.width - 10, 10);
            verify(area.activeFocus);
            keyClick(Qt.Key_Return);
            keyClick("t");
            const height = area.height;
            for (let n = 0; n < 8; n++)
                keyClick(Qt.Key_Return);
            // It grows with what is written, and what comes next makes room.
            wait(50);
            verify(area.height > height);
            verify(textItem("Go").mapToItem(area, 0, 0).y > area.height);
            mouseClick(textItem("Go"));
            compare(lastSent().tapped.typed.about, "One\nt" + "\n".repeat(8));
        }

        function test_the_way_back_leads_to_the_page_one_was_on() {
            const names = Array.from({ length: 40 }, (_, n) => row("Row " + n));
            const list = { name: "s", title: "S", body: names };
            const body = () => find(main, item => item.pageCount !== undefined);
            say(list);
            body().turn(1);
            say({ name: "s/task", title: "Task", body: names });
            compare(body().page, 0);
            body().turn(2);
            say({ name: "s/task/list", title: "List", body: [] });
            say({ name: "s/task", title: "Task", body: names });
            compare(body().page, 2);
            say(list);
            compare(body().page, 1);
            // Whoever comes from elsewhere begins at the top.
            say({ name: "t", title: "T", body: [] });
            say(list);
            compare(body().page, 0);
        }

        function test_a_larger_tablet_has_the_same_size_in_the_hand() {
            const button = { kind: "button", text: "Do it", act: { do: "change_zone" } };
            const screen = { name: "large", title: "Large", body: [row("One"), button] };
            const high = () => {
                const line = textItem("One");
                return line.mapToItem(tablet, 0, line.height).y - line.mapToItem(tablet, 0, 0).y;
            };
            say(screen);
            const onTheMove = high();
            for (const one of tablets.slice(1)) {
                take(one);
                say(screen);
                fuzzyCompare(high(), onTheMove * one.scale, 1);
                // All of it is used, and a tap meets what it is on.
                const leaf = find(main, item => item.keyboard !== undefined);
                fuzzyCompare(leaf.width * one.scale, one.across, 1);
                fuzzyCompare(leaf.height * one.scale, one.down, 1);
                mouseClick(textItem("Do it"));
                compare(lastSent().tapped.act, { do: "change_zone" });
            }
        }

        function test_the_keyboard_lies_over_nothing_that_is_needed() {
            const leaf = find(main, item => item.keyboard !== undefined);
            const rows = Array.from({ length: 60 }, (_, n) => row("Line " + n));
            say({ name: "keyboard", title: "Keyboard", body: rows });
            const pages = find(main, item => item.least !== undefined && item.most !== undefined);
            const before = pages.y;
            leaf.keyboard = 500;
            wait(50);
            compare(pages.y, before - 500);
            leaf.keyboard = 0;
            wait(50);
            compare(pages.y, before);
        }

        function test_every_screen_of_the_app_is_drawn_data() {
            return tablets.map(one => Object.assign({ tag: one.name }, one));
        }

        function test_every_screen_of_the_app_is_drawn(one) {
            take(tablets.find(it => it.name === one.name));
            // Of all of them only these take more than one page, and none more on a larger tablet.
            const inPages = /^(join|settings(\/(about.*|accounts\/new))?|week-.*)$|zone$/;
            const tooLong = [];
            const lines = read(Qt.resolvedUrl("screens.jsonl")).split("\n").filter(line => line);
            verify(lines.length > 0);
            const body = find(main, item => item.pageCount !== undefined);
            lines.forEach((line, n) => {
                const screen = JSON.parse(line);
                say(screen);
                verify(textItem(screen.title));
                compare(thinLines(), [], screen.name);
                if (body.pageCount > 1 && !inPages.test(screen.name))
                    tooLong.push(screen.name + " has " + body.pageCount + " pages");
                for (let page = 0; page < body.pageCount; page++) {
                    const name = String(n + 1).padStart(2, "0") + "-" + screen.name.split("/").join("-") + "-" + (page + 1);
                    grabImage(main).save("pictures/" + one.name + "-" + name + ".png");
                    body.turn(1);
                    wait(20);
                }
            });
            compare(tooLong, []);
            // And as it is with the tablet turned.
            turnTablet(true);
            const names = [];
            lines.forEach(line => {
                const screen = JSON.parse(line);
                if (names.includes(screen.name))
                    return;
                names.push(screen.name);
                say(screen);
                verify(screen.body.every(block => block.kind !== "hours") || body.pageCount === 1);
                grabImage(main).save("pictures/" + one.name + "-wide-" + screen.name.split("/").join("-") + ".png");
            });
        }
    }
}
