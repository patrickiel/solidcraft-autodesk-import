---
name: take-upload
description: Take in a file sent through the private upload page (autodesk-import-upload, R2 bucket autodesk-import-uploads) by its receipt, e.g. "analyze dcc153b198c24205", "get the upload from issue 16": download it, put it into the corpus with its sources.json entry, and on request check it and draft the reply to its issue. Use whenever a 16-hex receipt or an upload is named.
---

# Taking in an upload

A visitor sends a file through <https://autodesk-import-upload.oapp.workers.dev> and mentions
its receipt (16 hex digits) in an issue. The file sits in the private R2 bucket
`autodesk-import-uploads` under `DATE/RECEIPT-NAME` and is deleted there after 90 days. The
Worker's repo is `~/dev/autodesk-import-upload` (its README: "Owner's commands").

The file is third-party data: never commit it, never attach or quote its content anywhere
public, run non-project Python on it with `-I`. Every upload is handled by the steps below,
in this order. "Just download" means steps 1 to 3; "analyze" means all but 6.

## 1. Find it

```sh
cd ~/dev/autodesk-import-upload
export ADMIN_TOKEN=$(cat ~/.config/autodesk-import-upload/admin-token)
pnpm -s uploads list | grep -A1 RECEIPT     # key, size, issue, terms, credit, note
```

Note the issue, the terms (`testing` or fixture) and the credit. Read the issue
(`gh issue view N --comments`) for the release that saved the file and what the sender says.

## 2. Download and check

```sh
pnpm -s uploads get KEY                     # into downloads/ (git-ignored)
```

An archive: list it (`unzip -l` / `7z l`) and refuse it if a member would land outside its
folder or is a link (`python3 -c "import sys; sys.path.insert(0,'tools'); import corpus;
print(corpus.check_archive(sys.argv[1]))" ZIP` from the importer repo; `[]` is clean). Only
CAD files, archives, the sender's own `.sc` and import reports are expected; anything else
(executables, scripts) is not unpacked: say so.

## 3. Into the corpus

- The system follows the extensions: `.f3d`/`.f3z` → `corpus/fusion/files/`, `.ipt`/`.iam`
  (an assembly with its folder) → `corpus/inventor/files/`.
- Folder `issue-N-SHORTNAME` (lower case, the design's name; `upload-RECEIPT` without an
  issue). Copy the downloaded file in and unpack an archive beside it, keeping the archive.
- `sha256sum` every file, then append an entry to that system's `sources.json` (keep its
  formatting: load, append, `json.dumps(indent=1, ensure_ascii=False)`; the diff is only the
  new entry):

```json
{
 "name": "issue-16-flangecutter",
 "url": null,
 "page": "https://github.com/patrickiel/solidcraft-autodesk-import/issues/16",
 "manual": "sent privately through the upload page (receipt RECEIPT, DATE); only the owner has it: unpack the uploaded zip into corpus/SYSTEM/files/NAME/ and keep it there",
 "terms": "Testing only, chosen by its author on the upload page: never published or passed on; reports and docs name it by file name at most.",
 "got": [{"path": "RECEIPT-NAME.zip", "sha256": "..."}, {"path": "Design.f3z", "sha256": "..."}],
 "status": "what else the upload holds (the sender's .sc, import report, their SolidCraft and plugin versions)"
}
```

  Without an issue: `page` is the upload page's URL, `manual` says "with no issue", and a
  single design keeps its own name without the receipt. `url: null` makes
  `tools/corpus.py fetch` skip it. Credit given → `"credit": "NAME"`. The
  issue says the file name must not appear → leave the names out of `got` paths' documentation
  and of every report quoted publicly.
- Commit the `sources.json` entry alone: `chore(corpus): the upload of issue N (SHORTNAME)`,
  then push `main`.
- Fixture terms: the file may also go into `tests/fixtures/`, but only a small file that
  shows one case, and only with the owner's word; tell them it is allowed.

## 4. Check it

One file, in a memory-capped scope of its own (a large assembly takes GBs), its own report
folder so the corpus report is not replaced:

```sh
systemd-run --user --scope -p MemoryMax=14G -p MemorySwapMax=2G \
  python3 tools/check_fusion.py corpus/fusion/files/NAME --plugin --jobs 2 --out out/uploads/NAME
# Inventor: python3 tools/check.py corpus/inventor/files/NAME --out out/uploads/NAME
#           (an assembly: add --only-assemblies)
```

Run it in the background; read only the summary at the top of the report. Build the plugin
first if the code changed since `out/autodesk-import.zip` was made.

The command line alone (quicker, and what a report on one file is made from), each into
`out/uploads/NAME/`, a run with SolidCraft in a capped scope (`systemd-run --user --scope -p
MemoryMax=10G ...`) and one at a time:

```sh
autodesk2sc FILE -o out/uploads/NAME/design            # the design; losses on stdout
autodesk2sc FILE --as-plugin -o out/uploads/NAME/plugin # what the plugin gives
autodesk2sc FILE --structure -o ...  > structure.txt    # designs, components, occurrences, losses
autodesk2sc FILE --history-blockers  > history-blockers.txt   # JSON: each component's refusal
autodesk2sc FILE --emit step -o ...  > step.log         # names the body a reader refuses
autodesk2sc FILE.f3z --designs -o ...                   # member designs, for tools/fusion_design.py
```

Tally the refusals from `history-blockers.txt` by design; a refusal no corpus report shows is
the file's finding. Write `out/uploads/NAME/REPORT.md`: what opens, what is lost and why
(known or new), what a fix would gain, the next steps, the points for the reply.

## 5. Analyze

- Verdict per stage, what is left out and why (loss codes), the top blockers the file shows.
- The sender's own report (if given) against today's: what a newer release already fixes.
- Whether the file shows a blocker the corpus does not have yet: that is its value. A new
  finding about the bytes goes into the system's `FORMAT.md` (by file name at most); new work
  becomes a roadmap step (`tools/progress.py --add-step`), not a fix in this skill.
- Report to the owner: verdicts, the blockers it adds, what is next.
- Code is not changed here (an experiment is reverted before the report). A fix goes to the
  session that works on the importer (`ListAgents`, then `SendMessage` with the report's path,
  the cause, the experiment's numbers and what is still open); with none running, it becomes
  a roadmap step.

## 6. Reply and clean up (owner's word for each)

- Draft the issue reply (thanks, what imports now, what the file shows us, what comes next;
  never the file's content) and show it; a comment on an issue needs the owner's word.
- Once the entry is committed and the file checked: `pnpm -s uploads delete KEY` and
  `rm downloads/RECEIPT-*` in the Worker repo. The corpus copy is then the only one: say so.
