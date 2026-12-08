import { copy, definePlugin, fetch } from "@spotlight/api";

async function post() {
  try {
    const response = await fetch("https://example.test/echo", {
      method: "POST",
      headers: { "Content-Type": "text/plain" },
      body: "hello",
    });
    copy(`${response.status} ${response.ok} ${await response.text()}`);
  } catch (error) {
    copy(`failed: ${(error as Error).message}`);
  }
}

async function json() {
  const response = await fetch("https://example.test/word");
  const word = (await response.json()) as { word: string };
  copy(word.word);
}

export default definePlugin({ commands: { post, json } });
