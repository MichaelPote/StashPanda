import { describe, expect, it } from "vitest";
import { hiddenChangeMessage, highlightPair, noDiffMessage, parseUnified } from "./parseUnified";

describe("noDiffMessage", () => {
  it("names a change of mode alone, as `git diff` prints it with no hunk", () => {
    const parsed = parseUnified("diff --git a/run.sh b/run.sh\nold mode 100644\nnew mode 100755\n");
    expect(parsed.files[0]).toMatchObject({ oldMode: "100644", newMode: "100755", hunks: [] });
    expect(noDiffMessage(null, parsed)).toBe("Only the file mode changed, from 100644 to 100755. The file is now executable.");
    const back = parseUnified("diff --git a/run.sh b/run.sh\nold mode 100755\nnew mode 100644\n");
    expect(noDiffMessage(null, back)).toBe("Only the file mode changed, from 100755 to 100644. The file is no longer executable.");
  });

  it("says why a nested repository and a submodule with untracked files have no lines", () => {
    const empty = parseUnified("");
    expect(noDiffMessage("nestedRepository", empty)).toContain("Git repository of its own");
    expect(noDiffMessage("submoduleUntracked", empty)).toContain("files it does not track");
  });

  // The diffs below are `git diff -U0` output for files whose `git diff -w` is empty.
  const crlfToLf = "diff --git a/crlf.txt b/crlf.txt\n--- a/crlf.txt\n+++ b/crlf.txt\n@@ -1,3 +1,3 @@\n-a\r\n-b\r\n-c\r\n+a\n+b\n+c\n";
  const whitespace =
    "diff --git a/ws.txt b/ws.txt\nold mode 100644\nnew mode 100755\n--- a/ws.txt\n+++ b/ws.txt\n@@ -1,5 +1,5 @@\n" +
    "-\tone\n-\ttwo\n-x  y\n-end  \n-last\n\\ No newline at end of file\n+    one\n+    two\n+x y\n+end\n+last\n";

  it("names a change of line endings that Ignore whitespace or Ignore CR at EOL hides", () => {
    expect(noDiffMessage(null, parseUnified(""), { text: crlfToLf, truncated: false, ignoreWhitespace: true, ignoreCrAtEol: false })).toBe(
      "Only the line endings changed, which is hidden by 'Ignore whitespace'. Line endings changed from CRLF to LF on 3 lines.",
    );
    const back = crlfToLf.replace(/\r/g, "").replace(/^\+(.)$/gm, "+$1\r");
    expect(noDiffMessage(null, null, { text: back, truncated: true, ignoreWhitespace: false, ignoreCrAtEol: true })).toBe(
      "Only the line endings changed, which is hidden by 'Ignore CR at EOL'. Line endings changed from LF to CRLF on at least 3 lines.",
    );
  });

  it("names both buttons when each of them hides the change of line endings", () => {
    expect(hiddenChangeMessage({ text: crlfToLf, truncated: false, ignoreWhitespace: true, ignoreCrAtEol: true })).toBe(
      "Only the line endings changed, which is hidden by your whitespace settings. Line endings changed from CRLF to LF on 3 lines.",
    );
  });

  it("names each kind of whitespace change, with the mode change Git still shows", () => {
    const shown = parseUnified("diff --git a/ws.txt b/ws.txt\nold mode 100644\nnew mode 100755\n");
    expect(noDiffMessage(null, shown, { text: whitespace, truncated: false, ignoreWhitespace: true, ignoreCrAtEol: false })).toBe(
      "The file mode changed, from 100644 to 100755. The file is now executable. Otherwise, only whitespace changed, which is hidden by 'Ignore whitespace'. " +
        "A line break was added at the end of the file. Indentation changed from tabs to spaces on 2 lines. " +
        "Whitespace was removed from the end of 1 line. Spacing between words changed on 1 line.",
    );
  });

  it("counts lines Git does not pair one for one without naming their change", () => {
    const text = "diff --git a/f b/f\n--- a/f\n+++ b/f\n@@ -1,2 +1 @@\n-a b\n- \n+a  b\n";
    expect(hiddenChangeMessage({ text, truncated: false, ignoreWhitespace: true, ignoreCrAtEol: false })).toBe(
      "Only whitespace changed, which is hidden by 'Ignore whitespace'. Whitespace changed on 2 lines that Git does not pair one for one.",
    );
  });

  it("says nothing of a hidden change when the diff without the options is empty too", () => {
    expect(hiddenChangeMessage({ text: "", truncated: false, ignoreWhitespace: true, ignoreCrAtEol: false })).toBeNull();
    expect(noDiffMessage(null, null, { text: "", truncated: false, ignoreWhitespace: true, ignoreCrAtEol: false })).toBe("No differences to show.");
  });

  it("falls back to the plain message", () => {
    expect(noDiffMessage(null, parseUnified(""))).toBe("No differences to show.");
    expect(noDiffMessage(null, null)).toBe("No differences to show.");
  });
});

describe("highlightPair", () => {
  it("marks changed words separated only by whitespace as one run", () => {
    const { old, new: next } = highlightPair("# stays on the upload routes", "# stops reading request fields on the upload routes");
    expect(old).toEqual([
      { text: "# ", changed: false },
      { text: "stays", changed: true },
      { text: " on the upload routes", changed: false },
    ]);
    expect(next).toEqual([
      { text: "# ", changed: false },
      { text: "stops reading request fields", changed: true },
      { text: " on the upload routes", changed: false },
    ]);
  });

  it("reports where words were removed with nothing put in their place", () => {
    expect(highlightPair("a b c", "a c").removedAt).toEqual([2]);
    expect(highlightPair("call(x, y)", "call(x,").removedAt).toEqual([7]);
    expect(highlightPair("one two three", "one").removedAt).toEqual([3]);
  });

  it("reports no removal where the removed words were replaced", () => {
    expect(highlightPair("a b c", "a x c").removedAt).toEqual([]);
  });

  it("marks only the whitespace added next to punctuation", () => {
    const { old, new: next } = highlightPair("defaultValue: false})", "defaultValue: false })");
    expect(old).toEqual([{ text: "defaultValue: false})", changed: false }]);
    expect(next).toEqual([
      { text: "defaultValue: false", changed: false },
      { text: " ", changed: true },
      { text: "})", changed: false },
    ]);
  });

  it("marks a whitespace-only change between unchanged words, and a removed space's place", () => {
    const { new: next } = highlightPair("a b", "a  b");
    expect(next).toEqual([
      { text: "a ", changed: false },
      { text: " ", changed: true },
      { text: "b", changed: false },
    ]);
    expect(highlightPair("x = 1", "x =1").removedAt).toEqual([3]);
  });

  it("leaves a whitespace-only change unmarked when whitespace is ignored", () => {
    expect(highlightPair("a b", "a  b", true).new).toEqual([{ text: "a  b", changed: false }]);
    expect(highlightPair("false})", "false })", true).new).toEqual([{ text: "false })", changed: false }]);
    expect(highlightPair("x = 1", "x =1", true).removedAt).toEqual([]);
  });
});
