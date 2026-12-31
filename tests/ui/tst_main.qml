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

    TestCase {
        name: "Main"
        when: windowShown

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

        function say(screen) {
            const whole = JSON.stringify(screen);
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
            for (const [text, sent] of [["One", act("One")], ["On", act("Off")], ["Back", { do: "back" }]]) {
                mouseClick(textItem(text));
                compare(lastSent().tapped.act, sent);
            }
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
            const rows = Array.from({ length: 13 }, (_, n) => row("Row " + n));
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
            say({ name: "k", title: "K", body: [much, much, much] });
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

        function test_every_screen_of_the_app_is_drawn() {
            const lines = read(Qt.resolvedUrl("screens.jsonl")).split("\n").filter(line => line);
            verify(lines.length > 0);
            const body = find(main, item => item.pageCount !== undefined);
            lines.forEach((line, n) => {
                const screen = JSON.parse(line);
                say(screen);
                verify(textItem(screen.title));
                for (let page = 0; page < body.pageCount; page++) {
                    const name = String(n + 1).padStart(2, "0") + "-" + screen.name.split("/").join("-") + "-" + (page + 1);
                    grabImage(main).save("pictures/" + name + ".png");
                    body.turn(1);
                    wait(20);
                }
            });
        }
    }
}
