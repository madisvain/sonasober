---
name: estonian-wording
description: Look up Estonian words offline (meanings, examples, synonyms, register, usage notes) in EKI's ühendsõnastik, generate correct word forms (cases, verb forms) and spell-check Estonian text. Use when writing, reviewing, translating or choosing words for Estonian text, such as UI copy, documents or messages, instead of fetching sonaveeb.ee.
---

# Estonian wording

Two local tools sit in this skill's directory. They answer in milliseconds and work offline.

- `eki.jsonl`: EKI ühendsõnastik, one word per line. The same content Sõnaveeb shows.
- `sonasober`: Vabamorf: spell checking, word analysis and word forms.

## Look up words

Exact headwords, one `-e` per word:

```sh
grep -F -e '{"w":"kinnitus",' -e '{"w":"heakskiit",' <skill-dir>/eki.jsonl
```

Look up the base form (`kinnitama`, not `kinnitan`). The file has no inflected forms. A word with several homonyms has one line per homonym (`hom`).

Find candidates by meaning: search definitions and examples, and list only the headwords:

```sh
grep -F 'heakskiit' <skill-dir>/eki.jsonl | grep -o '^{"w":"[^"]*"'
```

Each line is `{"w","hom","type"?,"m":[meaning, …]}`. Meanings are in Sõnaveeb's order. Fields of a meaning, all optional:

- `d` definitions, `ex` example sentences, `syn` synonyms
- `pos` word class: `s` noun, `v` verb, `adj` adjective, `adv` adverb, `prop` proper noun, `postp`/`prep` adposition, `konj` conjunction, `interj` interjection, `num` numeral, `pron` pronoun
- `reg` register: `kõnek` colloquial, `hrv` rare, `van` dated, `uus` new word, `murd` dialect, `rhv` folk usage, `hlv` derogatory, `aja` historical, `vulg` vulgar, `lastek` child language, `luulek` poetic, `unar` obsolete. Other codes follow Sõnaveeb's abbreviations.
- `state`: `mööndav` acceptable but not preferred, `endine` former name, `põhinimi` main name
- `lvl` learner level (A1–C1), `note` and `mnote` usage notes, `rel` related meanings by relation type (`sarnane` similar)

Prefer words whose meaning has no `reg` and no `state` for neutral text such as UI copy. Use the examples to check how the word combines with others.

If a word has no line, the file may not cover it yet. Then fall back to `https://sonaveeb.ee/search/unif/dlall/dsall/<word>`.

## Word forms

Do not guess case endings or verb forms. Generate them:

```sh
<skill-dir>/sonasober --forms raamatukogu kirjutama
```

It prints the lemma and part of speech, then one form per line: `sg ill  raamatukogusse`. An inflected word works too (`--forms kirjutasime` lists `kirjutama`). Variants on one line are all correct (`pl p  puid, puusid`).

When homonyms inflect differently, both paradigms are mixed (`palk`: `sg g  palga, palgi`). Pick one with its singular genitive: `--forms --hint palga palk` (palk, salary) or `--hint palgi` (palk, log).

To see what a word form is, analyse it:

```sh
<skill-dir>/sonasober --analyze palkadele kirjutasime
```

`palkadele -- palk S pl all`. Several readings are separated by `;`. `tundmatu` means Vabamorf does not know the word. `muutumatu` means it does not inflect.

Form codes: `sg`/`pl` singular/plural; `n` nimetav, `g` omastav, `p` osastav, `ill` sisseütlev, `adt` lühike sisseütlev, `in` seesütlev, `el` seestütlev, `all` alaleütlev, `ad` alalütlev, `abl` alaltütlev, `tr` saav, `ter` rajav, `es` olev, `ab` ilmaütlev, `kom` kaasaütlev. Verbs: `ma`/`da` infinitives, `n` `d` `b` `me` `te` `vad` present, `sin` `s` `sime` `site` `sid` past, `ksin` `ks` conditional, `o` `ge` `gu` imperative, `nud` `tud` participles, `takse` `ti` impersonal, `v` `tav` present participles, `vat` quotative, `neg o` negative imperative.

## Check spelling

Run the finished Estonian text's words through the spell checker:

```sh
<skill-dir>/sonasober kinnitaja heakskiitmine raamtukogu
```

It prints `word -- OK`, or `word -- Vigane, soovitan: …` with suggestions, best first. Punctuation and capitals are fine. It checks spelling and inflected forms, not word choice or grammar.
