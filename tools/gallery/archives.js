.pragma library

// The gallery's archive pages (shell decision 165, yazi's `extract`): Open
// with on an archive (`O`: Extract here, Reveal), an encrypted archive's
// password ask, and an extraction in the task list. setUp returns the
// window size, or null for another page.
//   g: {root, link, keys, mouse, fake}

const pages = ["FilesExtract", "FilesExtractPassword", "FilesExtractTask"];

// clips.zip in the fake folder.
const zip = 4;

const extracting = {
    id: 7,
    kind: "extract",
    title: "Extract clips.zip",
    state: "running",
    done_bytes: 201000000,
    total_bytes: 318000000,
    done_files: 0,
    total_files: 1
};

function setUp(name, g) {
    const one = {
        tabs: [g.fake.view(g.root.cwd).tabs[0]],
        cursor: zip,
        yanked: [],
        yanked_count: 0
    };
    switch (name) {
    case "FilesExtract":
        g.root.reset(one);
        g.link.asked({
            kind: "pick",
            id: 21,
            title: "Open with:",
            options: ["Extract here", "Reveal"]
        });
        return Qt.size(1000, 560);
    case "FilesExtractPassword":
        g.root.reset(Object.assign({}, one, {
            tasks: 1
        }));
        g.link.tasks = [extracting];
        g.link.asked({
            kind: "input",
            id: 22,
            title: "Password for \"clips.zip\":",
            body: "Wrong password.",
            value: "hunter22",
            cursor: 8,
            origin: "top",
            secret: true
        });
        return Qt.size(1000, 560);
    case "FilesExtractTask":
        g.root.reset(Object.assign({}, one, {
            tasks: 1
        }));
        g.link.tasks = [extracting].concat(g.fake.tasks.slice(2));
        g.keys.overlay = "tasks";
        return Qt.size(680, 440);
    }
    return null;
}
