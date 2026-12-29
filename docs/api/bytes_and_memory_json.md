## Summary

What `hex` and `memory` print with `--json`.

## Contract

Places, lengths and sizes are numbers in bytes. Bytes are text of two hex digits each with a space
between them. A value is text, written as the command shows it, so that a number of 64 bits or a
fraction arrives as it is. What is not there or not known is `null`.

| Command | What comes back |
|---|---|
| `hex show` | `file`, `size`, `at`, `bytes` |
| `hex read` | `at`, `field` (the path of the save field there), `readings` (a value for each kind) |
| `hex fields` | a list of the named places of a save, with `path`, `offset`, `length` and the value |
| `hex digest` | the checksums, each under its name |
| `hex find` | a list of `at`, `length` |
| `hex find <folder>`, `hex find --mods` | `searched`; `files` with `mod`, `file`, `places` (`at`, `length`, `inside`: the `file` in an archive and the place `at` in it), `has_more`; `not_read` with `file`, `why` |
| `hex checksum` | a list of `rule`, `way`, `at`, `length` |
| `hex follow` | a list of `at` (in the first file), `places` (one for each file), `from_end`, `type`, `times` (kept so many times as large), `values` (one for each file), `name` |
| `hex key` | `key`, `length`, `from`, `is_text`, or null when there is none |
| `hex rows` | `from`, `length` (of a record), `count`, `has_count` (the number stands before the list), `columns` with `offset`, `name`, `length`, `type`, `is_same`, and `rows` with `at`, `cells`; without `--at` and `--search` the lists that have names, each with `name`, `from`, `length`, `count` |
| `hex strings` | a list of `at`, `kind`, `text` |
| `hex files` | a list of `at`, `length`, `kind`, `name`, `note`, `unpacked_length`, `unpacked_kind`; `written` is the path with `--files`. For a folder or `--mods`: `searched`, `in` with `mod`, `file`, `files`, and `not_read` |
| `hex compare` | a list of `first` and `second`, each with `at` and `length`; a length of 0 is a gap. With `--with`: `count`, and `differences` with `name`, `name_there` (what an entry of a list is called in the second file when it has moved), `first` and `second`, each with `at`, `length`, `value`, or nothing where the file does not have it |
| `hex table` | a list of `at`, `bytes_for_a_letter`, `table` (as it is written down) |
| `hex survey` | `size`, `entropy`, `counts` (how often each of the 256 bytes is there), `blocks` with `at`, `entropy` |
| `hex code` | `instructions` with `at`, `bytes`, `text`, `target`, `memory`, `meaning` (a function, a text or a value it speaks of); and `pattern`, which finds them in another version |
| `hex uses` | `of` (the addresses), `count`, `uses` with `address`, `at`, `text`, `is_code` |
| `hex template` | `template`, `count`, `fields` with `depth`, `name`, `type`, `at`, `length`, `value`, `comment`; `messages` with `level`, `text`; `outputs`; `fault` |
| `hex notes` | a list of `name`, `at`, `length`, `type`, `value`, `note` |
| `hex templates`, `hex scripts` | a list of `name`, `path` |
| `hex tools` | a list of `id`, `name`, `program`, `website`, `opens_files`, `goes_to_places`, `template_format`, `opens_tables` |
| `memory programs` | `programs` with `id`, `name`; `not_changed_because` |
| `memory table` | `version`, `entries` with `entry`, `found_at`, `value`, `is_on` |
| `memory get` | `id`, `at`, `value`, `choice` |
| `memory group` | `count`, `groups` with `at`, `places` (`value`, `at`, `place`) |
| `memory scan`, `next`, `back`, `found` | `count` of all places, and `places` with `at`, `place`, `value` as far as `--limit` goes |
| `memory show` | `at`, `place`, `bytes` |
| `memory uses` | `count`, `uses` with `at`, `place`, `text`, `is_code` |
| `memory remembered` | a list of `id`, `name`, `key`, `values` with `entry`, `value` |
| `memory structure` | `at`, `members` with `offset`, `length`, `type`, `value`; with `--against` or `--since` those that differ, with `offset`, `length`, `value`, `other`, `is_same` |
| `memory template` | as `hex template` |
| `memory key` | without a word a list of `key`, `does` |
| `memory undo` | `what`, `restored`, `left` (places where the game has written since) |
| `memory rows` | without a word a list of `id`, `name`, `note`, `columns`; of a known list `list`, `count`, and `rows` with `row`, `at`, `away` (metres), `values` (`id`, `value`, `choice`); around a place as `hex rows` of one list, where `from` and `at` are addresses |
| `memory watch` | a list of `at`, `place`, `text`, `count`, `registers`; with `--places` an `instruction`, its `offset` from the beginning of a thing, and `places` with `at`, `place`, `count`, `value`, `begins`, `registers` |
| `memory trace` | `steps` with `at`, `place`, `text`, `depth`, `registers` (before the instruction); `end`: `never-there`, `returned`, `enough` or `stopped` |
| `memory loaded` | `loaded` and `count` of the plugins; `is_loader_missing`; `plugins` with `file`, `mod`, `is_loaded`, `reasons`, those that are missing first; `others`, the loaded files that are neither a plugin nor of Windows, with `path`, `mod`, `is_of_game` |
| `memory changes` | `program`; `count` and `places` with `at`, `place`, `is_code`, `before`, `now`, `text_before`, `text_now`, `leads_to`, `author`; `authors` with `author`, `count`; `side_by_side` with `place`, `first`, `second`; `packed`. An author has `kind` (`game`, `outside`, `memory`, `unknown`), `file`, `mod` |
| `memory speed` | `speed`, where 1 is as usual |

A template that stops half way still gives the fields it found, and `fault` says why it stopped.

## Errors

The words that say why, on the error output, and an exit code that is not 0. Nothing is printed as JSON then.
