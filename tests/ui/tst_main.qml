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
            const field = { kind: "field", id: "city", label: "City", value: "", act: { do: "find_zone" } };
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
            // Another screen begins anew.
            say({ name: "d", title: "D", body: [field] });
            compare(input().text, "");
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

        function test_every_screen_of_the_app_is_drawn() {
            const lines = read(Qt.resolvedUrl("screens.jsonl")).split("\n").filter(line => line);
            verify(lines.length > 0);
            const body = find(main, item => item.pageCount !== undefined);
            lines.forEach((line, n) => {
                const screen = JSON.parse(line);
                say(screen);
                verify(textItem(screen.title));
                for (let page = 0; page < body.pageCount; page++) {
                    const name = String(n + 1).padStart(2, "0") + "-" + screen.name + "-" + (page + 1);
                    grabImage(main).save("pictures/" + name + ".png");
                    body.turn(1);
                    wait(20);
                }
            });
        }
    }
}
