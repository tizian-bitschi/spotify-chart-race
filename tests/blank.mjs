import {readFileSync, writeFileSync} from "node:fs";
import {execFileSync} from "node:child_process";

if (process.argv[2] === "render") {
    const seconds = Number(readFileSync("index.html","utf8").match(/data-duration="([^"]+)"/)[1]);
    if (process.env.TEST_CONCURRENT_OUTPUT) {
        writeFileSync(process.env.TEST_CONCURRENT_OUTPUT, "other job", {flag: "wx"});
    }
    for (const pct of [0, 5, 10, 11, 24, 90, 99, 100]) {
        console.log("@hf-progress " + JSON.stringify({code: "encode", pct}));
    }
    execFileSync("ffmpeg", [
        "-v", "error", "-f", "lavfi", "-i", "color=s=1080x1920:r=30",
        "-frames:v", String(Math.round(seconds * 30)), "-preset", "ultrafast",
        process.argv[process.argv.indexOf("--output") + 1]
    ]);
}
