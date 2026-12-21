import { appendFileSync, readFileSync } from "node:fs";
import { join } from "node:path";

const folder = process.env.FAKE_GITHUB!;
const args = process.argv.slice(2);
const said = args.join(" ");
const { push, requests } = JSON.parse(readFileSync(join(folder, "github.json"), "utf8"));
appendFileSync(join(folder, "asked.txt"), `${JSON.stringify(args)}\n`);

if (said === "auth status") process.exit(0);
else if (said === "api user") console.log(JSON.stringify({ login: "someone", id: 7 }));
else if (said === "api repos/getilao/store") console.log(JSON.stringify({ permissions: { push } }));
else if (said === "api --method POST repos/getilao/store/forks") console.log('{ "full_name": "someone/store-1" }');
else if (said.startsWith("pr list")) console.log(JSON.stringify(requests));
else if (said.startsWith("pr create")) console.log("https://github.com/getilao/store/pull/9");
else process.exit(1);
