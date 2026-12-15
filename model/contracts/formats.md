# acmodel input files and how they are read

acmodel reads eight kinds of input file. Each has one strict reader in `src/acmodel/model/`:

| File | `schema_version` | Reader |
|---|---|---|
| `ours/model/model.json` | `acmodel.model.v1` | `read_model` |
| `ours/model/rules/<topic>.json` | `acmodel.rules.v1` | `read_rules` |
| `ours/model/data/<table>.json` | `acmodel.data.v1` | `read_data` |
| `ours/model/sources.json` | `acmodel.sources.v1` | `read_sources` |
| `ours/model/exports.json` | `acmodel.exports.v1` | `read_exports` |
| `ours/model/bindings.json` | `acmodel.bindings.v1` | `read_bindings` |
| an account state snapshot (local only) | `acmodel.state.v1` | `read_state` |
| `ours/prefs/defaults.json` (the preference layer, read as it is) | `1` | `read_prefs_defaults` |

The engine host also reads each engine's `engine.json` (`acmodel.engine.v2`), in the engine's home outside
any repository, with the same rules (see "Engines" at the end).

A reader returns the file's JSON document only after checking all of it. Otherwise it fails with one
`model_file_invalid` error per problem (`codes.json`):
- `ref` is the JSON pointer (RFC 6901) of the value; the empty pointer means the whole file;
- `detail.path` is the file, and `detail.format` is the reader (`acmodel.rules.v1`, …, `prefs.defaults`);
- `detail.reason` names the problem, and `key`, `expected` or `literal` say more.

**What the readers check:** the JSON level, `schema_version`, every member's type, the id grammar, and that
no member is unknown or missing. **What they do not check:** meaning across members and files, which is the
static check's (`acmodel check`, see "The static check" below). That covers references that resolve,
duplicate ids, status values, non-empty provenance, conflicts and the expressions themselves.

## Reading JSON

| Rule | Refused as `reason` | `ref` |
|---|---|---|
| The file can be read. | `unreadable` (`exception_type`, `raw_text`) | `""` |
| UTF-8 without a byte order mark. | `bom_present`; `utf8_invalid` (`offset` of the first bad byte) | `""` |
| JSON syntax (RFC 8259). | `syntax_invalid` (`line`, `column`) | `""` |
| No object repeats a key. Python's `json` would keep the last one silently. | `key_duplicate` (`key`) | the repeated key |
| No float literal: non-integer numbers are decimal strings (`"0.1"`). `1.0` and `1e3` are floats too. | `float_literal` (`literal`) | the value |
| No `NaN`, `Infinity` or `-Infinity`. | `constant_invalid` (`literal`) | the value |
| Integers lie within ±(2<sup>53</sup> − 1), the Runtime's canonical range. | `integer_out_of_range` (`literal`) | the value |
| Strings are valid Unicode: no lone surrogate from a `\u` escape. | `string_invalid` | the value or key |

## Shapes

| Rule | Refused as `reason` |
|---|---|
| A member must have its type: `string` (never empty), `integer`, `boolean`, `object` or `array`. | `type_invalid` (`expected`) |
| An object holds only the members listed below. | `member_unknown` (`key`) |
| A required member is present. Nothing has a default. | `member_missing` (`key`) |
| Of members that exclude each other, exactly one is present. | `member_conflict` or `member_missing` (`key`, `expected` lists them) |
| A value is one of the listed values, or in its range, or matches its grammar. | `value_invalid` (`expected`, `literal`) |
| An id matches its grammar. | `id_invalid` (`literal`) |

`schema_version` is checked first. If it is missing or wrong, that is the only error reported.

An optional member that is absent has exactly the meaning given here. Where none is given (for example
`counts_on`), a computation that needs it refuses; there is no default.

### Ids

| Grammar | Used for |
|---|---|
| **id**: `[a-z][a-z0-9_.-]{0,95}` | entity, rule, period, table, column, source, model, engine, variant and preference ids; state labels and entity classes |
| **unknown id**: `unk.` followed by `[a-z0-9_.-]{1,92}` | unknowns |
| **fact key**: `[a-z0-9][a-z0-9._:-]{0,127}`, the Runtime's identifier grammar | readings (`reading`, `live.fact`, `live.reference_fact`, the state's `readings`) |

The expression language uses the same grammars (`src/acmodel/ids.py`): the target of `read:` is a fact key,
every other reference target is an id.

### Common values

- **expr**: a non-empty string in the expression language (#424 design §3.4). The reader does not parse it;
  the static check does.
- **date**: `YYYY-MM-DD`, a real calendar date.
- **dimension**: `none`, `time`, `count`, `value` or `amount:<id>`.
- **note**: a non-empty string, never read by the tool.

### Provenance entries

`provenance` is a list of entries; `kind` selects the members. Required members are listed first, then
optional ones in brackets.

| `kind` | Members |
|---|---|
| `source` | `source` (id from `sources.json`), `locator` [`revision`, `quote`] |
| `ruling` | `ref`, `where`, `date` |
| `measurement` | `ref`, `date` [`by`, `evidence`, `role` and its members] |
| `guide` | `ref` [`source` (id from `sources.json`), or `role` and its members] |
| `logic` | `ref` |
| `pending_check` | `ref` [`by`] |

**Roles** (#424 ACM-PROV). A measurement, and a guide row that is a live reading, says what it is for with `role`:

| `role` | Meaning | Its members |
|---|---|---|
| `supplement` | a neutral constant that no public source gives, supplemented from observation | `searched` (a list of ids from `sources.json`: the sources checked that have no value) [`samples` ≥ 1 and `successes` ≤ `samples`, together] |
| `behaviour` | a confirmation of how the game behaves; never the provenance of a number | none |

- **A drop rate**: in the provenance of a `random` rule whose `drop` is a `rate`, every `supplement` carries
  `samples` and `successes` (`member_missing`). A drop from `samples` holds them already.
- **Refusals** (`model_file_invalid`): another `role` is `value_invalid`; a `supplement` without `searched`, or
  with only one of `samples` and `successes`, is `member_missing`; `searched`, `samples` or `successes` beside
  `behaviour`, or beside a guide row's `source`, is `member_unknown`, and without any `role` `member_missing`
  (`role`). A guide row names `source` or `role`, not both (`member_conflict`).
- **`role` may be absent for now:** the static check warns of a measurement without it (see "Provenance classes"
  below).
- **`by`** names a role, such as the team that measured, never an instance, a device or an account.
- **Account data has no kind here.** Inventories, levels, formations, what an account farms and its ledger income
  are account state, never a rule or a data row; an output that reads the account state is per-account and is
  refused from every shared output (`per_account`).

## `model.json` (`acmodel.model.v1`)

| Member | Value |
|---|---|
| `model_id` | id |
| `files` | `{"rules": [...], "data": [...]}`: the model's files, relative to the folder of `model.json`. Each path is `rules/…json` or `data/…json`, with segments `[a-z0-9][a-z0-9_.-]*`. |
| `periods` | the period entities (resets), see below |
| `numeraire` | the id of the `value` entity that values are counted in (#424 ACM-PRICE 2.2 (1); see "The objective" under "The economy") |
| `engines` | a list of `{engine_id, interface, min_version}`. `interface` is `acmodel.engine.v2`; `min_version` is digits separated by dots. Where an engine's code lives is local configuration, never this file (#424 design D-4). |
| [`note`] | |

A period is `{id, unit, reset_minute, utc_offset_minutes}` [`note`]:
- `reset_minute` is 0–1439 (the minute of the day of the reset);
- `utc_offset_minutes` is −720 to 840;
- `unit` is `day`, `week` (adds `reset_weekday`: `mon` … `sun`), `month` (adds `reset_day`: 1–28) or `days`
  (#424 ACM-PRICE 3.4), a period of a fixed number of days such as a 14-day season: it adds `length` (2–366, its
  days) and `anchor_date` (`YYYY-MM-DD`, the date of one of its resets).

## `rules/<topic>.json` (`acmodel.rules.v1`)

Members: `entities`, `rules` and `unknowns`, all required lists (they may be empty).

**Entities** (`kind` selects the members):

| `kind` | Members |
|---|---|
| `resource` | `id` [`reading`, `note`] |
| `store` | `id`, `holds` (resource id) [`reading`, `note`] |
| `activity` | `id` [`note`] |
| `entity_class` | `id`, `attributes` (attribute id to a column type, as in data files) [`note`] |
| `window` | `id`, `starts_at_unix_s`, `ends_at_unix_s` (integers ≥ 0) [`note`] |
| `value` | `id` [`note`]: the unit values are counted in, which `numeraire` names (#424 ACM-PRICE 2.2 (1)). It holds no stock and has no reading: it is no pool, no flow consumes or produces it, and nothing binds it. |

Periods are entities too; they are declared in `model.json`.

**Rules:** `id`, `kind`, `subject` (entity id), `logic`, `provenance`, `status` [`when` (expr; absent means
always), `unknowns` (unknown ids), `supersedes` (rule ids), `note`]. `kind` selects the members of `logic`:

| `kind` | `logic` members |
|---|---|
| `cap` | `cap_kind` selects the rest. `hard` and `storage`: `on_reach` and exactly one of `value` (expr) and `reading` (fact key). `soft_read`: `reading` and `on_reach`. `income` (#424 ACM-PRICE 3.3), what a period may earn: `value` (expr), `per` (period id) and `on_reach` [`from` (activity ids: the activities whose income it counts; absent means every activity that produces the resource or moves into it)]; it takes neither `reading` nor `reference`. `on_reach` is `block_all_income`, `stop_production`, `discard`, `void_at_reset` or `{"block_income_from": [activity ids], "other_income": "notice_only"}`. `hard`, `storage` and `soft_read` may add [`reference` (expr): with a `reading` only, the cap's value in the reference state, which the economy's steady state reads instead of the reading (#424 ACM-PRICE G-A); it must not read the account state. The reference state is neutral (ruling 126 A): the value is the same for every account, never this account's level] and [`per` (period id): with `on_reach` `void_at_reset` only, the period at whose resets the cap voids what lies above it; absent means every day (G-C)]. A `reference` beside a `value` is `member_conflict`, a `per` with another `on_reach` `member_unknown`. |
| `regen` | `amount`, `every` [`while` (absent means always)], all expr |
| `flow` | [`consumes`, `produces` (resource id to expr; a product may instead be `random:<id>`, naming a `random` rule), `moves` (`from`, `to`, `amount`), `counts_on` (`success` or `attempt`), `batch` (`min`, `max`), `requires` (gate rule ids)] |
| `exchange` | `gives`, `takes` (resource id to expr) [`limit` (expr)] |
| `limit` | `max` (expr), `per` (period id) [`shared_with` (activity ids; absent means not shared)] |
| `cooldown` | `min_interval` (expr) |
| `gate` | `irreversible` (boolean), `origin` (`any` or `person`) [`requires` (expr; absent means no state condition), `prefs` (preference keys)] |
| `random` | exactly one of `pity_chain` (`rate`, `hard_pity`, `carry_over` (boolean) [`p_up`, `guarantee_after_miss` (boolean), `spark`]), `drop` (`rate`, or `samples` ≥ 1 with `successes` ≤ `samples`) and `outcomes` (a non-empty list of `{p, then}`, `then` being resource id to expr) |
| `derive` | `value` [`round` (`floor`, `ceil` or `half_even`; absent means exact), `general_logic` (expr), `live` (`fact`, `comparison`, `reference_fact`, `offset`), `estimate` (below)]. `comparison` is `eq`, `not_eq`, `less_than`, `less_than_or_equal`, `greater_than` or `greater_than_or_equal`, as in the Runtime's fact references. |
| `engine` | `engine` (engine id), `op` (`evaluate`, `predict` or `search`), `inputs` (id to expr), `metrics` (ids) |
| `objective` | a goal sink of the economy (#424 ACM-PRICE 2.2, PRICE-2a; see "The objective" under "The economy"). `tier` selects the rest. `main`, a main goal: `value` (expr), what one unit of the subject, a resource, is worth in value units. `secondary`, the reference demand, whose subject is the numeraire: `demand` and `costs` (table ids), `value` (expr), what one training point is worth in value units, and `horizon` (expr), the time the demand's counts are spread over. It reads no preference. |
| `weight_ref` | `file`, `pointer` (a non-empty JSON pointer), `compares_to` (output id) |
| `no_use` | a declared zero (#424 ACM-PRICE addendum 2.1 §3.2, PRICE-2b-2): the subject, a pool (a resource), has no use. `reason` (text, why) [`holds_when` (text, the account condition it holds under; absent means always) and `facts` (a non-empty list of fact keys, the neutral facts the resource side checks that condition with on the instances), which go together (`member_missing`)]. It has no value and no expression. Its provenance names the public pages the reason rests on. |

**The estimate of a provisional derive** (`estimate`, #424 ACM-PRICE addendum 2.1 §3.7, PRICE-2b-2) says what range
the derive's point value stands for, so that the impact assessment can move it (PRICE-4). `value` stays the point value
everywhere: the steady state, `run` and the economy read only it, and nothing reads the estimate but the coverage section
and the checks below.
- It is allowed only on a rule of status `provisional`; on any other it is `member_unknown`.
- Its members: `basis` (`variants`, a choice the pack makes at run time, by variant; `samples`, a supplement from
  observation; `statistics`, a public statistics site; `design`, a design value), `covers` (`activities`, a non-empty list
  of the activities whose amounts per run the estimate describes [`holds_when`, text, the account condition the point value
  holds under, never which account; `facts`, fact keys that check it]), and exactly one of `of` (an expression: the quantity
  the point value averages, written with the unknowns it averages over, `unknown:<id>.<member>`; the range is its value
  over every scenario of them, each point of a discrete one and the enclosure of a continuous one) and the pair `low` and
  `high` (expressions, the two ends). `of` with `low` or `high` is `member_conflict`, neither `member_missing` (both with
  `expected` `["of", "low"]`), and `low` without `high` or the reverse `member_missing`.
- Which variants it covers is given by the unknowns `of` reads; which stages, shops or projects by `covers.activities`;
  which accounts by `covers.holds_when`.

Absent members of `pity_chain` mean: `p_up` 1 (every top-tier pull is the target), `guarantee_after_miss` false
and no `spark`. The run computes a `pity_chain` and a `drop` (see "Random rules" under "The run"); `outcomes`
and `random:<id>` products are read and type-checked, and not evaluated yet. The run computes `distribution` as
written here (see "Unknowns" under "The run").

**Unknowns:** `id` (unknown id), `kind`, `question`, `status`, `provenance` [`note`, and the range form named by
`kind`]:
- `interval`: `{low, high}` (expr);
- `variants`: variant id to `{member id: expr}`;
- `distribution`: `family` selects the rest. `uniform`: `low`, `high`; `triangular`: `low`, `mode`, `high`;
  `beta_from_samples`: `samples` ≥ 1, `successes` from 0 to `samples`; `empirical`: `values` (a non-empty list
  of expr).

The range form may be absent here. An unknown without one is a missing input, and a computation that needs
it fails.

## `data/<table>.json` (`acmodel.data.v1`)

| Member | Value |
|---|---|
| `table` | id |
| `key` | a column id, or a non-empty list of distinct column ids |
| `columns` | column id to `{type, …}`: `integer` and `decimal` add `dimension`; `enum` adds `values` (a non-empty list of ids); `boolean` and `id` add nothing |
| exactly one of `rows` and `external` | inline rows, or `{"kind": "external_dataset", "source", "sha256" (64 lowercase hex), "fetched_at"}` |
| [`provenance`] | table-level provenance, for rows without their own |
| [`note`] | |

- No column may be called `status` or `provenance` (`value_invalid`).
- **A row** holds exactly the key columns, the value columns and `status` [`provenance`]. A key column that
  `columns` does not list holds ids.
- **Cells:**
  - `integer`: a JSON integer, or a string `-?(0|[1-9][0-9]*)`;
  - `decimal`: a JSON integer, or a string `-?(0|[1-9][0-9]*)(\.[0-9]+)?`;
  - `boolean`: true or false;
  - `enum`: one of `values`;
  - `id`: an id.

## `sources.json` (`acmodel.sources.v1`)

`sources`: a list of `{id, title}` [`url`, `class`, `note`]. The ids mirror the guide's source list, so that one
page has one id.

`class` (#424 ACM-PROV) is what the source is: `wiki`, `drop_stats` (a drop statistics site), `datamine` (data
read from the game's files) or `official` (the publisher's own). Another value is `value_invalid`. It may be
absent for now: the static check warns of a source without it (see "Provenance classes" below).

## `exports.json` (`acmodel.exports.v1`)

| Member | Value |
|---|---|
| `thresholds` | a list of `{id, from, form}` [`round`, `note`]: `id` is an id, unique among the thresholds; `from` is the id of a `derive` rule; `form` is `constant` (the rule's value) or `fact_offset` (the offset of the rule's `live`); `round` is `floor`, `ceil` or `half_even` (absent means exact) |
| `tables` | a list of tables, each `{table_id, game, row_key, columns, rows}` [`note`] (below) |
| `scoring` | a list of `{id, template}` [`note`]: `id` is an id; `template` a file relative to the model folder, `/`-separated segments `[a-z0-9][a-z0-9_.-]*` ending in `.json` |
| [`acceptances`] | a list of `{output, accept_provisional: {ref, until}}` [`note`]: `output` is an output id (`rule:<id>`, `general_logic:<id>`, `threshold:<id>`); `ref` names the ruling or board comment, `until` the pending check. Absent means none. An acceptance of a pool's price (`price:<pool>`, PRICE-4a) holds instead exactly one of `accept_provisional: {ref, until, binds, scope, flips}` and `accept_zero: {ref, scope, until}` (see "`acmodel export prices`"); `binds`, `scope` and `flips` on any other output, and `accept_zero` on one, are `member_unknown`, and their absence on a price's `accept_provisional` `member_missing`. |
| [`prices`] | `{unit_milli}` [`note`] (#424 ACM-PRICE 4.2, PRICE-4a): the game's price unit κ, an integer ≥ 1: one value unit is `unit_milli` thousandths of a priority. One per game; two games' prices are never compared (137 K2). Absent, `export prices` refuses (`member_missing`); `export values` compares it with the κ of the prices it reads. |
| [`values`] | a list of values (#464 W1, below): what one run of a rule of the schedule is worth, which `export values` computes and a value binding of `bindings.json` writes into the rule's `fixed_value_milli`. Absent means none; `export values` then refuses (`member_missing`). |
| [`note`] | |

**A value** (#464 W1; `acmodel export values`) says what one run of a schedule's rule brings in, in the model's own
terms, never by a rule id of the schedule (the binding names the rule). Members: `id`, `terms`, `runs`, `round`
[`cost_paid_by_pool`, `exclude`, `note`]:
- `id` is an id, unique among the values (`model_id_duplicate`, `namespace` `value`).
- `terms`: a non-empty list. Each term is exactly one of (`member_missing` or `member_conflict`, with `expected` both):
  - `{activity, times, per}` [`ref`, `note`]: an activity of the model run `times` per `per`; what one execution brings
    in and takes out is what its active flows produce, consume and move into or out of a resource (an activity with no
    active flow is `rule_reference_missing`, `expected` `rule.flow`);
  - `{resource, amount, times, per}` [`ref`, `note`]: `amount` of a resource, `times` per `per` (an activity's term takes
    no `amount`: `member_unknown`). This is the term for what comes in at a rate, where the model's flow reads what a
    store holds and so the account state.
- A quantity (`times`, `amount`) is an exact number, an integer, a decimal or a ratio of two integers (`-12`, `2.5`,
  `3/4`), or `rule:<id>`, the value of a rule of the run: what `rule:` reads in an expression, a derive, cap, limit, or a
  random rule's pity chain or drop (`rule_reference_missing` otherwise, with `found`; a regen, say, has no value). It is
  never an expression: write a derive for anything to compute. A boolean is `expr_dimension_mismatch` (`operator`
  `value`), and a resource's `amount` of another resource's dimension too (`operator` `amount`).
- Only an `amount` takes a sign (a negative one is what a run takes out). `times` written as a number is above 0, as
  `runs.count` is: 0 or a negative number is `value_invalid` (with `literal`, at the member), since a term that happens
  no times is no term, and a negative count would turn what comes in into what goes out.
- `per` is a period of model.json, or `run`: `times` once per run of the rule. (`run` is that word, never a period's id.)
- `runs`: `{count, per, ref}` [`note`]: how many times the rule runs per period `per` (a period of model.json), a
  positive exact number (`value_invalid` otherwise), with where that comes from (the schedule's clock times, say).
- `cost_paid_by_pool`: the resources whose spending the rule declares in the schedule's `consumes`, which the Runtime
  takes off itself by their valuation: what one run takes out of them is not counted. A binding checks that the rule's
  `consumes` names exactly these pools (`value_consumes_mismatch`).
- `exclude`: a list of `{resource, reason, ref}` [`note`]: resources left out of the value whole, each with why and where
  that was decided; a value with any is `partial`.
- `round`: `floor`, `ceil` or `half_even`, always declared.
- No pool is named twice among `cost_paid_by_pool` and `exclude` (`value_invalid`).

**A table** becomes the Runtime's shared table `tables/<table_id>.json` (`actingcommand.table.v1`) of the
resource repository; see "`acmodel export tables`" below.
- `table_id` and every column `name` are ids; `game` is the table's game identifier and `row_key` a list of
  column names, both passed through to the table.
- `columns`: a list of columns, each with `name` and `type`; `type` selects the other members:

  | `type` | Members | Its cells in `rows` |
  |---|---|---|
  | `key` | none | a string |
  | `enum_string` | `allowed` (strings) [`nullable`, `valid_until`] | a string |
  | `integer` | `min`, `max` (integers), `scale` (an integer ≥ 1), `round` (`floor`, `ceil` or `half_even`) [`nullable`, `valid_until`] | `{"$model": "<output id>"}` |
  | `boolean` | [`nullable`, `valid_until`] | `{"$model": "<output id>"}` |

  `nullable` is a boolean, `valid_until` the id of a `window` entity (each column may add `note`). The scale
  and the rounding of a number are declared, never implicit.
- `rows`: a list of objects, each with exactly one member per column (by its name).
- A column name used twice is `value_invalid`. Nothing else of the Runtime's table rules is checked here: the
  Runtime's own validator checks the written table (the tool keeps no copy of its limits).

## State snapshot (`acmodel.state.v1`)

| Member | Value |
|---|---|
| `model_id` | id |
| `label` | id, neutral (`acct-1`); no device identifier |
| `readings` | fact key to `{value, observed_at_unix_ms, source}`: an integer, an integer ≥ 0 and a string |
| `entities` | class id to entity id to attribute id to an integer, string or boolean |
| `cleared` | a list of ids |

## `ours/prefs/defaults.json` (preference layer, `schema_version` 1)

The preference layer's own file, read as it is:
- `defaults`: preference key (id) to any JSON value;
- `kinds`: preference key to `safety` or `strategy`;
- `neutral`: preference key to any JSON value;
- [`game`, `schema`, `note`]: strings, not read by the tool.

Every key in `defaults` has a kind and every kind has a default (`member_missing`). Exactly the `strategy`
keys have a neutral value: a missing one is `member_missing`, and one for any other key is `member_unknown`.

## The static check (`acmodel check`)

`acmodel check <model> [--strict-provenance] [--report-supplements]` takes the model folder or its `model.json`.
It reads `model.json`, `sources.json` in the same folder, and every file that `model.json` lists. If a reader
refuses a file, the check reads the remaining files, reports every reader's errors and stops. Otherwise it checks
the rules below.
- It computes nothing, and it reports every problem at once, with exit status 1.
- Each error holds the file in `detail.path` and the JSON pointer in `ref`. In an expression, `position` is the
  character offset of the reference.
- The provenance classes are warnings, and errors only with `--strict-provenance` (see "Provenance classes"
  below). The warnings are reported with the errors, if there are any.
- On success `data` holds `path`, `model_id` and these counts: `entities` (periods included), `rules` (the
  active ones), `superseded`, `unknowns` and `tables`. With `--report-supplements` it also holds `supplements`.

### Duplicate ids

- **One namespace for the model:** the entities, periods, rules and unknowns of all files share one, so every
  id names one thing.
- **Separate namespaces:** tables, the row keys of each table, sources and engines each have their own.
- A second declaration is `model_id_duplicate`, with the `namespace` and the first declaration's place.
  References resolve to the first declaration.

### Status and provenance

| Entry | `status` | `provenance` |
|---|---|---|
| rule | `confirmed`, `pending` or `provisional` | a non-empty list |
| unknown | `pending` or `provisional` | a non-empty list |
| data row | `confirmed`, `pending` or `provisional` | its own non-empty list, or else the table's |
| data table | (none) | when present, a non-empty list |

- **Refusals:** another status is `rule_status_invalid`; an empty or absent provenance is
  `rule_provenance_missing`.
- **Sources:** every `source` that a provenance entry cites (a guide row's too), and every id of a `searched`, is
  in `sources.json` (`rule_reference_missing`, with `expected` `source`). So is the `source` of an external
  dataset.

### Provenance classes

The modelling data comes from public sources: a wiki, a drop statistics site, the game's data, the publisher. A
neutral constant that none of them gives may be supplemented from observation, marked as such; account data
never enters the model (#424 ACM-PROV). So the check tells these apart:

- **Every number of a confirmed rule or data row** has at least one provenance entry that can be a number's:
  - a `source`;
  - a `measurement` of `role` `supplement` with a non-empty `searched`;
  - a `ruling` or a `logic` entry (a design value, such as a floor);
  - a `guide` row counts as what it names underneath it: on a `source`, as a source; with a `role`, as a
    measurement of that role.

  A rule's numbers are the numbers and durations of its expressions (its `general_logic` and `when` too) and a
  drop's `samples` and `successes`; a row's are its cells of `integer` and `decimal` columns that are not key
  columns. A rule or row with only `behaviour` confirmations, pending checks, measurements without a role or
  guide rows without a class is `rule_provenance_unsourced` (`number_unsourced`, `found` its entries), at its
  provenance list (at the row, when the table's provenance is the row's). An empty provenance list is
  `rule_provenance_missing` already. Pending and provisional entries, unknowns and superseded rules are not
  checked: their values are not confirmed, or never read.
- **The classes are named:** a measurement without `role` is `rule_provenance_unsourced` (`role_missing`), a
  source of `sources.json` without `class` is `class_missing` (`entry` `source`), and a guide row that names
  neither a `source` nor a `role` is `guide_class_missing`, each at its entry.
- **Warnings for now.** Today's rule files were written before the classes, so each of these is a warning, which
  never changes the exit status. With `--strict-provenance` they are errors (exit 1). `bindings check --strict`
  and every command that runs the model do not read them: they never stop a binding, a run or an export.
- **`--report-supplements`** lists every supplemented value, so that it can be replaced when a public source
  appears: `data.supplements` holds, for each provenance entry of `role` `supplement` (a superseded rule's
  excepted), `path`, `ref` (the entry), `entry` (`rule`, `unknown`, `row` or `table`), `id`, and the entry
  itself as `provenance`. They are in the order the check reads them: the rules of the rule files, then their
  unknowns, then the data files.

### `supersedes`

- **A superseded rule** is one that any rule lists in `supersedes`. It stays in its file for history and is
  never read. The check reads only its `status`, `provenance` and `supersedes`.
- **References to it:** a reference to a superseded rule is `rule_reference_missing`, with `superseded_by`.
- **The target** of `supersedes` must be a rule.
- **Loops:** rules that supersede each other in a loop are `rule_cycle` with `via` `supersedes`.

### References

A reference that does not resolve to something of the expected kind is `rule_reference_missing`, with
`expected`, and `found` when the id names something of another kind. References to the data and to the account
state have their own codes.

| Where | Must name |
|---|---|
| a rule's `subject`; `cleared:<id>` | an entity of any kind (periods included) |
| a store's `holds`; the keys of `consumes`, `produces`, `gives`, `takes` and an outcome's `then`; `amount:<id>`; the `amount:<id>` dimension of a column or an attribute; a main objective's `subject`; each column of a secondary objective's costs table but its key (the error at that column of the data file) | a `resource` |
| `numeraire` of `model.json` | a `value` entity |
| a secondary objective's `subject` | the numeraire (`expected` `numeraire`) |
| `stock:<id>` | a `store` |
| `moves.from`, `moves.to` | a `resource` or a `store` |
| `block_income_from`, `shared_with`, an income cap's `from`, an estimate's `covers.activities` | `activity` entities |
| a `no_use` rule's `subject` | a `resource` (`expected` `resource`, with `found`) |
| `limit.per`, a cap's `per` | a period |
| `rule:<id>`; `weight_ref.compares_to` | an active rule |
| `cap:<id>`; `count:<id>`; flow `requires`; a `random:<id>` product | an active `cap`, `limit`, `gate` or `random` rule |
| `metric:<rule>.<name>` | an active `engine` rule and one of its `metrics`; the longest rule id that leaves a metric name is taken |
| `cost(<a>, <r>)`, `yield(<a>, <r>)`; `max_single_income(<r>, <cap>)` | an `activity` and a `resource`; a `resource` and an active `cap` rule |
| `unknown:<id>`; `unknown:<id>.<member>` | an `interval` or `distribution` unknown; a member that every variant of a `variants` unknown has. The longest unknown id that the target begins with is taken. |
| an engine rule's `engine` | an engine of `model.json` |
| a rule's `unknowns` | unknowns |
| `param:<id>` | nothing yet: the format declares no parameters, so a `param:` reference is always refused |

**Data references** (`data_reference_missing`, with `missing` `table`, `column` or `row`):
- `data:<table>[<key>,…].<column>`, a set `data:<table>`, and `lookup(<table>, <column>, …)` name a table of
  the model and a column it declares.
- The key has as many parts as the table's key, and for inline rows it matches a row. The key `$` in a `sum` or
  `count` matches every row.
- **A secondary objective** (#424 ACM-PRICE 2.3): `demand` and `costs` name tables of the model (`table`, at the
  member); the demand table declares the columns `count`, `points` and `main` (`column`, at `/logic/demand`); and
  the two are joined by key, so the key of each row of an inline demand table is the key of a row of the costs
  table (`row`, with `table` the costs table and `key` the row's key, at that row of the demand table's file).

**State references** (`state_reference_missing`, with `missing` `reading`, `entity_class` or `attribute`):
- **Fact keys.** A fact key is declared as the `reading` of an entity or of an active `cap` rule. `read:<fact>`,
  `live.fact` and `live.reference_fact` name a declared fact key. A mistyped key is found here, before a run
  looks for it in a state snapshot.
- **Entities.** In `entity:<class>[<id>].<attr>`, `<class>` is an `entity_class` entity, and `<attr>` one of its
  `attributes`.

**Not checked here:** three checks belong to the run (see "The run" below):
- preference keys (`pref:<key>`, a gate's `prefs`), which the run reads with the preferences;
- the entity ids of the state (`entity:<class>[<id>]`);
- the dimensions of expressions (`expr_dimension_mismatch`). They need the types of `read:`, `pref:` and
  `metric:` values, which the run gives.

### Pending rules and unknowns without a range

- **A pending rule** is usable only through an unknown with a range. So it lists in `unknowns` at least one
  unknown that has its range form (`interval`, `variants` or `distribution`).
  - If it lists none, that is `rule_pending_unbounded` with `reason` `no_unknown`.
  - If it lists only unknowns without one, that is `reason` `unknown_unbounded`.
  - Both are reported at the rule's `status`.
- **An expression** that references an unknown without its range form is `rule_pending_unbounded`
  (`unknown_unbounded`), at the expression.

### Where `pref:` may appear

A preference is read only in the expressions of a `gate` rule (#424 design D-2, as ACM-PRICE 2.2 (7) changes it).
Anywhere else, unknowns and every member of an `objective` rule included, `pref:` is `rule_pref_misplaced`: the
objective gives values that are the same for every account, and the preferences are a layer of their own above
them (ruling R18).

### Conflicts

- **The rule.** Two active rules of the same kind hold the same subject and slot. That is `rule_conflict`,
  reported at the later rule.
- **`supersedes`.** When one rule lists the other in `supersedes`, the superseded one is not active, so they do
  not conflict.
- **`when`.** A `when` does not separate two rules. A value that changes with a condition is one rule with
  `if(…)`.

| Kind | Slot |
|---|---|
| `cap` | `cap_kind` |
| `limit` | `per` |
| `regen`, `flow`, `exchange`, `cooldown`, `random`, `objective`, `no_use` | the subject alone |
| `gate`, `derive`, `engine`, `weight_ref` | none: their rules never conflict |

### Loops

- **Nodes:** every active rule, every `interval` or `distribution` unknown, and every member of a `variants`
  unknown.
- **Links:**
  - A node links to the rules and unknowns that its expressions name.
  - `cost(<a>, <r>)` and `yield(<a>, <r>)` link to the flow rules of activity `<a>`.
  - `max_single_income(<r>, <cap>)` links to the cap, to the flow rules that produce `<r>` or move into it, and
    to the `storage` cap of each store that such a flow moves out of.
  - A flow's `requires` links to its gates, and a `random:<id>` product to its random rule.
  - A derive's `general_logic` is only compared with its value, and nothing reads it, so it links nothing; nor does
    its `estimate`.
- **Refusal:** a loop is `rule_cycle` with `via` `reference`. `members` are its nodes, sorted (`rule:<id>`,
  `unknown:<id>` or `unknown:<id>.<member>`). The error points at the first member's first link into the loop.

### Declared zeros and estimates (#424 ACM-PRICE PRICE-2b-2)

These read the static judgement of coverage (see "Coverage" under "The economy"), which needs every reference
resolved: the check makes them only when it found nothing else.
- **`no_use_contradicted`** (addendum 2.1 §3.2): a pool declared zero is covered: it has a main objective (`goal`), a
  demand row takes it (`costs`), or an activity takes it and brings in a covered pool that is not declared zero (`use`,
  with the `activities`). A use that leads only to other declared zeros is no use, so it never contradicts. The error is
  at the declaration, and nothing of the model is computed while it stands.
- **`no_use_condition_incomplete`**: a pool's uses lead directly to another declared zero (an activity takes the pool and
  brings that zero in), whose `facts` the pool's declaration does not all hold (`downstream`, `missing`): the pool is
  zero only where its downstream zero is, so its condition is its own and theirs together. Each declaration answers for
  the zeros its uses lead to directly; those answer for theirs. A pool that is neither covered nor declared zero is
  unknown, never 0.
- **An estimate's checks** (addendum 2.1 §3.7). Check 1, one of `of` and `low`/`high`, is the reader's. Check 2, the
  point value within the range, needs the values: the run makes it (`estimate_outside_range`, see "Evaluation" under
  "The run"). Here:
  - check 3, **`estimate_basis_invalid`**: `basis` `variants` needs an `of` that reads a member of a `variants` unknown
    (`missing` `variants_unknown`); `samples` needs a `measurement` of role `supplement` in the rule's provenance
    (`supplement`), one with `samples` and `successes` when `of` reads a `beta_from_samples` distribution (`samples`);
  - check 4, **`estimate_scope_exceeded`**: each activity one of whose rules (a flow, a limit: a rule whose subject is the
    activity) reads the derive, directly or through other derives, is in `covers.activities`; `activities` are those that
    are not, and `read_by` their rules that read it. An estimate is never used for an activity it does not cover.

### External datasets

- **The local copy** of an external dataset is the file named by its `sha256` in the folder `paths.datasets`.
  That folder is set in the configuration (`contracts/cli.md`).
- **Refusals:** a copy that is absent or cannot be read is `data_external_missing`, at `/external`. A copy with
  another hash is `data_external_hash_mismatch`, at `/external/sha256`.
- The check never fetches anything.

## The run (`acmodel run`)

`acmodel run <model> --state <file>` computes the model's outputs for one account state. It reads:
- the model, and runs the static check. A model that does not check is refused with its errors, and nothing
  is computed;
- `exports.json` beside `model.json`, and the state snapshot, whose `model_id` must be the model's
  (`model_file_invalid`, `value_invalid`, at `/model_id`);
- the preference defaults `ours/prefs/defaults.json` of the same repository (`<model folder>/../prefs/`),
  only when the model reads a preference.

It then runs the model checks below, which also refuse the whole run, and evaluates the derivation graph.

### Types

Every number has a dimension (`amount:<resource>`, `time`, `count`, `value`, `none`), and a number literal is
`number`, which fits any dimension but `time`. The dimension rules of the operators and functions are those
of the expression language (`src/acmodel/expr/dimensions.py`). The references have these types:

| Reference | Type |
|---|---|
| `amount:<r>` | `amount:<r>` |
| `stock:<s>` | the amount of the resource the store holds |
| `cap:<c>`, `rule:<cap>` | the amount of what the cap's subject holds: the resource itself, or a store's resource |
| `rule:<derive>` | the type of its `value` |
| `rule:<random>` | `count` for a pity chain (its expected pulls), `none` for a drop (its chance) |
| `rule:<limit>`, `count:<limit>` | `count` |
| `read:<fact>` | the dimension of what declares the fact key: an entity's reading is the amount it holds, a cap's reading the cap's |
| `unknown:<id>.<member>` | the one type of the member in every variant |
| `unknown:<id>` | the one type of its bounds (`interval`, `uniform`, `triangular`, `empirical`); `none` for `beta_from_samples` |
| `data:<table>[…].<column>`, `entity:<class>[…].<attr>`, `lookup(…)` | an `integer` or `decimal` column has its `dimension`; a `boolean` column is a boolean |
| `pref:<key>` | from its value in the preference defaults: an integer is `number`, a boolean a boolean |
| `metric:<rule>.<name>` | `value` |
| `cleared:<id>` | a boolean |

### Model checks of the run

Each problem is one error, with the file in `detail.path` and the JSON pointer in `ref`; all are reported
together, with exit status 1.

**Dimensions** (`expr_dimension_mismatch`):
- **Inside each expression** of an active rule and of an unknown, by the rules of the expression language.
- **A reference without a type**: a preference whose value is a string, array, object or null, and a column
  or attribute of type `enum` or `id` (`operator` `reference`). So is a fact key declared with two
  dimensions (`operator` `read`).
- **Each member that expects a dimension**:

  | Member | Expects |
  |---|---|
  | a rule's `when`; regen `while`; gate `requires` | a boolean |
  | cap `value`, `reference` | the cap's dimension |
  | limit `max`; flow `batch.min`, `batch.max`; exchange `limit` | `count` |
  | regen `amount` | the amount of what its subject holds (a resource or a store) |
  | regen `every`, cooldown `min_interval`, objective `horizon` | `time` |
  | objective `value` | `value` (a number literal fits) |
  | flow `consumes`, `produces`; exchange `gives`, `takes` | the amount of the resource named by the key |
  | flow `moves.amount` | the amount that `from` holds, and the amount that `to` holds |
  | derive `general_logic` | the dimension of its `value` |
  | derive `estimate`: `of`, `low`, `high` | a number of the dimension of its `value`, never a boolean (`operator` `estimate`) |
  | derive `live.offset` | the dimension of `live.reference_fact`, which is that of `live.fact` (`operator` `live`) |
  | random `pity_chain.rate`, `pity_chain.p_up`, `drop.rate`, an outcome's `p` | `none` (a chance) |
  | random `pity_chain.hard_pity`, `pity_chain.spark` | `count` |
  | random: an outcome's `then` | the amount of the resource named by the key |
  | derive `value` with `round` | a number that is not `time` (`operator` `round`) |
  | the members of the variants of an unknown, the bounds of an interval or a distribution | one dimension (`operator` `variants`, `interval` or `distribution`) |
  | each key of `lookup(<table>, …)` | its key column's type; a key column of type `id` or `enum` (or none declared) cannot be looked up |

  `operator` names the member, and `operands` are the expected and the found type. The engine members are not
  checked here; their slice checks them.
- **A secondary objective's tables** (#424 ACM-PRICE 2.3): each column the economy reads is an `integer` or
  `decimal` column of its dimension. In the demand table `count` is a `count`, `points` and `main` are `none`; in
  the costs table the column of each resource is the amount of that resource. Another type or dimension is
  `operator` `demand` or `costs`, position 0, at the column (`/columns/<id>`, or its `/dimension`) of the data file.

**References** (`rule_reference_missing`):
- **Preference keys.** Every `pref:<key>` and every key of a gate's `prefs` is in the preference defaults'
  `defaults` (`expected` `pref`).
- **Rule values.** `rule:<id>` names a rule that has a value: a `derive`, `cap` or `limit` rule, or a `random`
  rule with a `pity_chain` or a `drop` (`expected` lists `rule.random.pity_chain` and `rule.random.drop`; one
  with `outcomes` is `found` `rule.random.outcomes`).
- **Caps.** A cap's subject is a resource or a store (`expected` `resource`, `store`), at its `subject`.
- **Flows.** `cost(<a>, <r>)` needs an active flow of `<a>` that consumes `<r>` or moves out of it;
  `yield(<a>, <r>)` one that produces `<r>` or moves into it; `max_single_income(<r>, <cap>)` a flow the cap
  blocks that brings `<r>`. Otherwise `expected` is `rule.flow`, and `target` the activity or the cap. An
  empty sum would be a number without a rule behind it.
- **Thresholds.** The `from` of a threshold names an active derive (`expected` `rule.derive`); in the
  `fact_offset` form it must have `live` (`expected` `rule.derive.live`). A threshold id given twice is
  `model_id_duplicate` (`namespace` `threshold`). A threshold of a boolean is `expr_dimension_mismatch`
  (`operator` `threshold`).

### Evaluation

**Nodes.** The outputs are:
- `rule:<id>`: the value of every active `derive` (its `value`, then its `round`), `cap` (its `value`, or its
  reading; never its `reference`, which only the economy's steady state reads), `limit` (its `max`) and `random`
  rule with a `pity_chain` or a `drop` (see "Random rules");
- `general_logic:<id>`: a derive's `general_logic`, computed beside its value and read by nothing;
- `threshold:<id>`: each threshold of `exports.json`. The `constant` form is the derive's value, the
  `fact_offset` form the value of its `live.offset`; then the threshold's `round`. The `fact_offset` form
  needs no reading.

Inside the graph, the amounts of flows and the members of unknowns are nodes too. Each node is computed after
what it reads, without recursion.

**Values** are exact. References read:
- `read:<fact>` and a cap's reading: the state's reading; `amount:<r>` and `stock:<s>`: the reading of the
  entity. A reading the state lacks is `state_reading_missing`, and so is an entity that declares no
  reading. There is no fallback to a constant.
- `entity:<class>[<id>].<attr>` and the members of `entity:<class>`: the state's entities. A class, entity or
  attribute the state lacks is `state_entity_missing`. A class in the state with no entities is an empty set.
- `cleared:<id>`: whether the state's `cleared` lists it.
- `data:` cells and `lookup`: the rows of the table; a cell of dimension `time` counts seconds.
  `lookup` finds the row whose key cells equal its keys (`data_reference_missing`, `row`, when none does).
- `cost(<a>, <r>)`: the sum of what the active flows of `<a>` consume of `<r>` and move out of it;
  `yield(<a>, <r>)`: the sum of what they produce of `<r>` and move into it.
- `max_single_income(<r>, <cap>)`: the largest single income that the cap blocks, over the flows it blocks
  and over the variants the node leaves open. It is general logic: computed from the rules and the data
  only, never from the account state, so no reading changes it. An income counts with its amount, and a move
  out of a store with at most the store's `storage` cap (one move takes at most a full store); an income that
  would need a state value and has no such cap blocks the output (`expr_eval_failed`,
  `evaluation_unsupported`, `found` `state`).

**Not evaluated yet** (`expr_eval_failed`, `evaluation_unsupported`; `found` names it): `metric:`, `count:` and
`pref:` references, `random:<id>` products, the rows of an external table, and a value rule's `when`. Every
output that needs one is blocked. The other rule kinds (regen, exchange, cooldown, gate, engine, objective,
weight_ref, no_use), and random rules with `outcomes`, are type-checked but not evaluated. `acmodel economy` reads the
flow, regen, cap, limit, gate and objective rules, and its coverage section the `no_use` rules (see "The economy").

**Unknowns.** A node that reads a discrete unknown is computed once per point of it, and once per point of each
further one that it reads under that choice. A continuous unknown is one enclosure, and what reads it is computed
by interval arithmetic (see "Unknowns" below). An output that read a discrete unknown lists `variants`
(`[{"unknowns": {<id>: <point>}, "value": …}]`), and a number that read any unknown its `range`.

**Status** of an output: the worst of what it read.

| Input | Counts as |
|---|---|
| a `confirmed` rule or data row; a reading | `confirmed` |
| a `provisional` rule or data row | `provisional` |
| an unknown it read; an unknown that a `pending` rule it read names; an unknown whose points a maximum ran over (`max_single_income`) | `provisional`, unless the output read that unknown and its sound range has one value at export precision (the no-effect rule, below) |
| a `pending` data row (a row cannot name an unknown) | blocked: `rule_pending_unbounded` (`no_unknown`, `id` `<table>[<key>]`) |

**Blocked outputs and partial runs.** An output that cannot be computed is `blocked` with its errors, and so
is every output that reads it. Outputs that do not read it are still computed. Each error is reported once,
at its own expression, with `needed_by`, the outputs it blocks; the run then exits with status 1.

**Notes** (`data.notes`; never errors): `ruling_overrides_general_logic`, for a derive whose value differs from
its `general_logic`. The value stands by its provenance, and the difference is reported.

**An estimate's range** (#424 ACM-PRICE addendum 2.1 §3.7, check 2; PRICE-2b-2). A derive with an `estimate` computes
it beside its value, in the same state, and nothing reads it: `of` over every scenario of the unknowns it reads (from its
lowest to its highest value, an enclosure counting with both ends), or the lowest value of `low` to the highest of
`high`. Every scenario of the value, both ends of an enclosure, lies in that range; otherwise the rule is blocked
(`estimate_outside_range`, with `value`, `low` and `high`, at the estimate), and so is every output that reads it. An
estimate that cannot be computed blocks the rule with its own errors. In the reference state of the economy's steady
state, an estimate that needs the account state is not checked: `run`, which reads the state, checks it.

### Unknowns

The keys are under `unknowns`, and `sensitivity.top_n`, in the configuration (`contracts/cli.md`); the code is
`src/acmodel/core/unknown.py` and `src/acmodel/expr/interval.py`.

**Discrete unknowns** are evaluated at their points, each a scenario: a `variants` unknown at each variant (by its
id), an `empirical` distribution at each of its values (by position: `0`, `1`, …).

**Continuous unknowns** (`interval`, and the `uniform`, `triangular` and `beta_from_samples` distributions) are one
enclosure each: from the lowest value of the low bound to the highest value of the high bound. Every bound is
evaluated, and bounds that may be out of order (low above high, a triangular mode outside them) are
`expr_eval_failed` (`range_invalid`) at the range form; they block what needs the unknown. The bounds of a
`beta_from_samples` rate are its Wilson bounds (see "Random rules"): it reads no expression.

**Ranges are sound enclosures.** Everything a continuous unknown reaches is computed by interval arithmetic with
exact rational bounds, so the `range` of an output is never narrower than its true range.
- **Exact where proven.** The structural monotonic check gives each continuous unknown a direction through every
  operator: `+`, `-` (its right side turned around), unary `-`, `min`, `max`, `clamp`, `floor`, `ceil`,
  `round_half_even`, `sum` and the flow sums are monotone in each operand; `*` and `/` are monotone in one operand
  when the other has one sign over its enclosure. When every unknown reaches the value only through such operators
  and in one and the same direction, the enclosure is attained, and `range` says `exact: true`.
- **Wider elsewhere.** Anything else is `exact: false`, and the enclosure may be wider than the true range:
  - an unknown that reaches the value in both directions (`unknown:<id> - unknown:<id>` gives [−w, w], not 0);
  - a product or quotient whose other operand may be of either sign (`x * x` across 0);
  - a condition the unknowns leave undecided: a comparison that holds for some of their values only. `if` then
    gives the enclosure of both branches, `and`, `or` and `not` stay undecided, `count` counts it as 0 or 1, and
    a boolean output that stays undecided shows `null`.
- **Refused, never guessed** (`expr_eval_failed`): a division by an enclosure that holds 0 (`division_by_zero`);
  `clamp` bounds that may cross (`clamp_bounds_invalid`); a `lookup` key that the unknowns leave open
  (`evaluation_unsupported`, `found` `interval`).

**The no-effect rule** decides on the sound range, by computation and never by a flag. An output that read
unknowns is provisional when its range holds more than one value at export precision: the value times
`unknowns.scale` (1000, milli), rounded half to even; a boolean counts as 0 or 1, an undecided one as both. It is
also provisional when it depends on an unknown it did not read (unresolved): one that a pending rule it read names
(the pending rule is uncertain only through it), or one whose points a maximum ran over.

**Sensitivity.** For each unknown an output read, its impact is the largest change of the output at export
precision while that unknown moves and the others are held at one of their points (each point of a discrete one,
the low and the high of a continuous one).
- **A discrete unknown:** two scenarios that chose different points of it, and the same point of every other
  discrete unknown both chose, are neighbours in it. The change between them is the largest difference of their
  values (of their enclosures, so the continuous unknowns count with their whole range).
- **A continuous unknown:** the width of the output's enclosure with that unknown free. When the output computes
  with other continuous unknowns, each of them is held at each of its ends in turn (the `impacts` node).
- **Listing.** An output that read an unknown lists in `sensitivity` its `sensitivity.top_n` (5) largest impacts,
  as `{"unknown", "impact"}` sorted by impact and then by id. An impact is an exact rational in the output's unit
  (time in seconds). It ranks the unknowns; the status does not rest on it but on the sound range.

**Sampling** (off by default: `unknowns.samples` is 0).
- **What is drawn.** With `unknowns.samples` = N, every output that read a distribution is computed N more times,
  with every distribution at one sample. The variants stay at their points, and the intervals and the
  `beta_from_samples` rates stay free, so a sampled value can be an enclosure.
- **Streams.** Each distribution has its own stream of `numpy.random.Philox`, keyed by `unknowns.seed` and the
  unknown's stream id (the first 8 bytes of the sha256 of `acmodel.stream.v1:<unknown id>`).
- **Chunks.** Sample s is the block the stream gives from counter s; the chunk k of `unknowns.chunk_size` samples
  starts at counter k × chunk size. So the chunk size never changes a sample.
- **Values.** A draw on (0, 1) is the middle of one of `unknowns.resolution` equal cells.
  - A `uniform` value is low + (high − low) × draw.
  - A `triangular` value comes from its inverse distribution function, with the square root rounded down to a
    multiple of 1 / resolution.
  - An `empirical` value is the one at position floor(word × n / 2<sup>64</sup>).

  All of it is integer and exact, the same on every platform and under every string-hash seed. A distribution
  whose bounds other unknowns leave open is not sampled (`evaluation_unsupported`, `found` `interval`).
- **Tallies.** At export precision, per choice of the output's discrete unknowns: the count, the totals of the low
  and the high ends, the lowest low and the highest high, each held to the int64 range. Beyond it is
  `expr_overflow` (`operator` `tally`, `max_bits` 63). A sample that cannot be computed blocks the output with its
  error.

### Random rules

The code is `src/acmodel/core/random.py`; the keys are `unknowns.drop_z`, `unknowns.wilson_digits` and
`random.max_transitions` (`contracts/cli.md`). Everything is exact, with no float, so a value is the same on
every platform.

**A pity chain** is the pulls toward one target:
- each pull is top-tier with chance `rate`, and surely when it is the `hard_pity`-th pull since the last top-tier
  one;
- a top-tier pull is the target with chance `p_up`, and surely when the last top-tier pull missed the target and
  `guarantee_after_miss` holds;
- with `spark`, the target is taken by exchange at pull `spark` of the chain when it has not come before;
- the pity count (the pulls since the last top-tier pull) and the guarantee that a chain leaves for the next
  chain, or for the next period when the target has not come, carry when `carry_over` holds; otherwise the next
  one starts fresh. A target from a top-tier pull leaves a fresh state, one taken by exchange the state of that
  pull. Spark points never carry.

Its value (`rule:<id>`, type `count`) is the **expected pulls to the target from a fresh start**, an exact
rational. The chances are integers over a common denominator: with `rate` = a/b and `p_up` = u/v, one pull
multiplies every mass by an integer over b·v. Without a spark the expectation has a closed form over the cycles
between top-tier pulls; with one, the exact DP runs to the spark.
- Its members are single values (`evaluation_unsupported`, `found` `interval`, when continuous unknowns leave
  one open) in their domains: `rate` from 0 to 1, `p_up` above 0 and at most 1, `hard_pity` and `spark` whole
  numbers of at least 1 (`value_invalid`, `operator` the member, `expected` `probability`,
  `positive_probability` or `positive_integer`, `found` the value).
- Its work, pulls × pity counts × guarantee states (the closed form counting as one pull, a spark as `spark`
  pulls; two guarantee states when a miss can be followed by the guarantee), is at most `random.max_transitions`
  (`budget_exceeded`, `expected` the limit, `found` the work, at the `pity_chain`).

**A drop** has the value (`rule:<id>`, type `none`) of its chance per run: its `rate`, which must lie in [0, 1]
for every value its unknowns allow (`value_invalid`, `expected` `probability`), or the **Wilson bounds** of its
`samples` and `successes`. A drop from samples counts as a continuous unknown of its own, named by the rule's
id: it shows its `range` and is listed in `sensitivity` under that id.

**A value too large to carry exactly.** A random rule's value whose numerator or denominator has more than
`expr.max_bits` bits (a long chain's expected pulls, say) is carried as its sound enclosure: the low end rounded
down and the high end up to `random.enclosure_digits` (12) decimal digits, with `exact: false`. So it is never
rounded silently: it shows a `range`, flows through the interval arithmetic and the no-effect rule like any
enclosure, and what reads it computes with bounds that fit. The exact value stays in the rule's provenance node
(`exact_values`, and so in `explain`). A value that fits stays exact.

**Wilson bounds** of n samples with k successes at z = `unknowns.drop_z` (a decimal string, 1.959964 for 95 %):
the centre (k + z²/2) / (n + z²) less and plus the half width z·√(k(n − k)/n + z²/4) / (n + z²). The square
root is taken with `math.isqrt` on the bounds scaled by 10<sup>d</sup>, d = `unknowns.wilson_digits` (6): the
low bound is rounded down and the high bound up to a multiple of 10<sup>−d</sup>, both exactly, so the bounds
hold the true interval and are rationals, the same on every platform.

### Output

`data` holds `path`, `model_id`, `state` (`path`, `label`), `run_id` and `work` (the run id and the work
counters of the cache, `cli.md`, "Cache"), and:
- `rules`: each value rule's output by id: `kind`, `status` (`confirmed`, `provisional` or `blocked`), `type`
  and, unless blocked, `per_account` (whether it read the account state) with `value`, or `variants` and
  `range`. A value that continuous unknowns leave open shows `range` instead of `value`, in a variant too:
  `{"low", "high", "exact"}`. An output that read an unknown adds `sensitivity`, and a sampled one `sampled`: a
  list, one entry per choice of its discrete unknowns, with `unknowns`, `samples`, `mean` (`low`, `high`: the
  means of the ends), and `low` and `high`, at export precision. A derive with `general_logic` holds it as
  `general_logic`, in the same shape.
- `thresholds`: by id, `form` and the same members. The number of the `fact_offset` form is `offset`, beside
  `fact`, `comparison` and `reference_fact`.
- `notes`.

A number is a string holding an exact rational (`"-250"`, `"7/2"`; time in seconds); a boolean is a JSON
boolean, or null when continuous unknowns leave it undecided.

The errors are ordered by file, pointer, code and then their whole canonical text, so that the order never
depends on which nodes the cache reused. The outputs, without `work`, are kept as
`runs/<run id>/outputs.json` under `paths.state_root`.

## The economy (`acmodel economy`)

`acmodel economy <model> --state <file>` checks and reads the model as `run` does, then solves the economy (#424
design 4.3 and 4.4, design-py 4.3; `src/acmodel/core/flow.py`): two linear programs generated from the rules,
solved by scipy's HiGHS and checked exactly. It computes only the graph nodes they read, through the cache as `run`
does. The configuration keys are under `lp`, `search` and `economy` (`contracts/cli.md`).

### What the programs model

- **Time.** One step is one day. Reset minutes and offsets are not read: the steady state looks the same from every
  step, and a plan starts at a reset of every day and week period.
  - **The steady cycle** (#424 ACM-PRICE 3.4) is the least common multiple of the lengths of the periods that have a
    fixed number of days: a `day` 1, a `week` 7, a `days` period its `length`. They are taken shortest first (by id
    among equals), each while the multiple stays at most `economy.max_cycle_steps` (28); one that would make it
    longer is relaxed (below). With a day and a week the cycle is 7 steps, with a 14-day period as well 14; with no
    period it is 1.
  - **Relaxed periods** (3.3). A `month` has no fixed number of days: it counts as 146097/4800 days (the mean of the
    Gregorian calendar's 400 years, exact). In the steady state a month and every period the cycle does not take are
    relaxed by rate; so are, in the plan, a month and every `days` period (the plan has no start date that would place
    its `anchor_date`). A limit or income cap of a relaxed period has one window, the whole program, and its value
    counts times the program's days over the period's (`value × steps ÷ days`). This is exact for the long-run
    average and drops only the order within the period. Each is listed in `relaxed`, by rule: `{rule, per, days,
    value}`, `days` the period's and `value` what it counts over the program. A `void_at_reset` cap of a relaxed
    period is refused (`void_at_reset`, at its `per`): its resets have no place in the cycle.
- **Stocks.** Each resource and store has a stock at every step boundary, never below 0. A store's stock is apart
  from the stock of the resource it holds.
- **Activities.** Each activity that is the subject of a flow has a count per step. One execution performs all its
  flows: what they consume and produce, and their moves. `counts_on` and `batch` are not read: in the programs every
  execution succeeds, and a batch is that many executions.
- **Moves.** A move whose amount comes from the rules and the data moves that amount per execution. A move whose
  amount needs the account state, such as a collection of what the store holds (`stock:<store>`), moves a variable
  amount, at most its store's storage cap per execution; its store must have a storage cap with a value, or in the
  steady state with a `reference` (`state`).
- **Regens.** A regen with an `every` of a day or less brings its amount times a day over `every` in each step. A
  longer `every` must be a whole number of days, and its amount comes whole in the first step and every that many
  steps after; in the steady state it must divide the cycle (`every`). An `every` that is not positive is
  `value_invalid`. A store's regen is its production. A `while` is read only when it says where production stops,
  in one of these two forms; any other is refused (`while`):
  - a store's regen, what the store's storage cap does (`stock:<store> < cap:<its storage cap>`);
  - in the steady state, a resource's regen that stops at a cap of that resource (#424 ACM-PRICE G-B):
    `amount:<resource> < cap:<cap>` (or `rule:<cap>`), the cap having a `value` or a `reference`, or
    `amount:<resource> < read:<fact>`, the fact being the reading of the one cap of that resource that has a
    `reference`. The cap's value (its `reference`, for a reading) is where the regen stops. In each step what the step
    consumes of the resource comes first, then what the regen brings, up to that value; the rest of the regen is lost
    (`lost_production`, at most what the regen brings in the step). Other incomes are not stopped. The cap is priced
    like any cap with a value, and its stock ends the cycle with exactly the stock it began with. The plan does not
    model it yet (`while`).
- **Caps:**
  - `hard` on a resource, with `block_all_income` or `discard`: its stock stays at or below the cap at every step
    boundary. What the cap blocks overflows: at most the step's income, never stock already held.
  - `hard` on a resource with `void_at_reset`, in the steady state (G-C): read as `discard`, but only at the resets
    of its `per` (every step boundary for a day, or without `per`; every seventh, from the first, for a week; every
    `length`-th for a `days` period the cycle takes). Between
    them the stock may exceed the cap; what lies above it at a reset is voided: it overflows in the step that ends at
    the reset, at most the income since the last reset. The plan refuses it (`void_at_reset`).
  - `income` on a resource, with `discard` or `block_all_income` (#424 ACM-PRICE 3.3): per window of its `per` (as
    a limit's, below; a relaxed period's at its rate), what the activities it counts bring into the resource (their
    products and their moves into it) less what the cap voids is at most its `value`. It voids, in each step, at most
    what they bring in that step, and the rest reaches the stock as usual; what it voids is never stock already held,
    and with a hard cap on the same resource the two together never remove more than the step's income. Other
    incomes (a regen, other activities) are not counted. Both programs read it, and it is priced like any cap with a
    value (`rule_prices`). The overflow among the losses is the least with what the cap voids aside.
  - `storage` on a store, with `stop_production`, `discard` or `block_all_income`: its stock stays at or below the
    cap, and production beyond it is lost (at most the step's production).
  - `soft_read` on a resource, with `block_income_from`: the plan reads it (see below). The steady state reads no
    account value, so it does not, but where a resource's regen stops at it (above).
  - A cap with a `reading` counts, in the steady state, at its `reference`, and so do `cap:<id>` and `rule:<id>` in
    what the steady state reads (G-A); `read:<fact>` still reads the account state. A `reference` that needs the
    account state is refused (`state`), as is a reading without a `reference`. The plan and `run` read the reading.
  - Any other subject or `on_reach` is refused, with `found` the subject's kind or the `on_reach`.
- **Limits.** Each window of the limit's period (one step for a day, seven for a week, `length` for a `days` period;
  the whole program, at its rate, for a relaxed one) counts the executions of its subject and of its `shared_with`
  activities: at most `max`.
- **Slots: concurrency as slot-hours** (#424 ACM-PRICE 3.1). A bound on how many executions run at once (a number
  of slots, such as four expeditions at a time) needs no format of its own. It is written as a resource of
  slot-hours:
  - a `resource` entity `slot.<name>`;
  - a `regen` of it: `amount` the number of slots, `every` `1h`, no `while`;
  - a `hard` cap of it: `value` `"0"`, `on_reach` `discard`;
  - each activity that holds a slot consumes its hours: `consumes` `slot.<name>` the hours it runs (an expression,
    such as `rule:<a derive of the hours>`).

  The cap of 0 voids every slot-hour not used in the step it comes in, so slots never carry over: a step gives at
  most slots × 24 hours of running. The cap's price is `{"low": "0", "high": null}`, and the slot's price is what one
  more hour of running is worth: an activity bound by the slots is worth, before its slot-hours, its slot price times
  its hours. Such a resource (any resource with an active hard cap whose `value` is the number 0) is a slot: it is no
  Runtime pool and its price is a diagnosis only, so `bindings check` and `bindings apply` refuse any entry that names
  it as a pool (`binding_mismatch`, `slot`; see "Bindings").
- **Gates.** A flow behind a gate of origin `person` (real payment) takes its activity out of both programs; the
  activity is listed in `excluded` (#424 design 4.7). A gate with no `requires`, no `prefs` and not irreversible lets
  the flow run. Any other gate is refused (`gate`).
- **Objectives.** The steady state's objective comes from the `objective` rules, its goal sinks (see "The
  objective" below). The plan reads none of them: its objective values its final stocks.
- **Not modelled yet**, each refused: `exchange` and `cooldown` rules; a `random:` product; a `when`; and an amount,
  cap, limit or objective value that reads an unknown (`unknown`), because each program solves single values. In the
  steady state, a pending flow is left out instead (below).
- **Pending flows** (the ACM-PRICE addendum, part 1). In the steady state, a flow whose `status` is `pending` and one
  of whose amounts reads an unknown is not refused: its activity is left out of the program and listed in
  `excluded_pending`, with the flow, the activity and the unknowns its amounts read. It is a structural gap: every
  price of its static component is then provisional, computed without that activity, and a component with no edge to
  it keeps its own status (`price_status`, see "Coverage" below; addendum 2.1 §3.3, PRICE-2b-2). Once the flow no longer
  reads an unknown (a measurement filled in), it is in the program again, and nothing is provisional for that reason. A flow of another status that reads
  an unknown, any other rule that does, and every such flow in the plan are refused (`unknown`).

Every refusal is `expr_eval_failed` (`evaluation_unsupported`, operator `economy`, `found` as named above) at the
rule, member or period, and blocks the output; nothing is approximated.

**Status** of each output: the worst of the rules, rows and readings it read. It is provisional when it depends on
an unknown it does not read: one that a pending rule it read names. Each amount, regen member, cap, limit, gate,
objective member and demand or costs row keeps its own status, so that each price has the status of its static
component (#424 ACM-PRICE 4.6, PRICE-2b-2; see "Coverage" below). The steady state's status is the worst of all of them
but those of the pending flows it leaves out, provisional when it leaves one out, and never better than any price's.

### The objective (`objective` rules; #424 ACM-PRICE 2.2, 2.3 and addendum 2.1 §4, PRICE-2a)

The steady state values everything in the unit of the numeraire, a `value` entity. That entity holds no stock, so
nothing can be kept in it: what counts is what the **goal sinks** bring in per cycle. Each sink is a column of the
steady state's program, per step, that takes something and brings value units.

**A main goal** is one `objective` rule of `tier` `main` per resource that is a main goal item (one that the game
sells for real money and that play can earn again and again, such as a premium currency):
```json
{"id": "goal.<item>", "kind": "objective", "subject": "<resource>",
 "logic": {"tier": "main", "value": "rule:w.<item>"}, "provenance": […], "status": "…"}
```
- `value` is what one unit of the resource is worth, in value units (dimension `value`; a number fits). It comes from
  the public exchange rates, as a rule with its provenance (`w.<item>`, of class `official` or `wiki`); it is data,
  never a preference.
- Its sink takes one unit of the resource for `value` value units, in any number.

**The secondary goal** is at most one `objective` rule of `tier` `secondary`, whose `subject` is the numeraire: the
reference demand, the training a neutral reference state still needs (ruling 108; the reference state is neutral,
ruling 126 A, below):
```json
{"id": "goal.training", "kind": "objective", "subject": "<the numeraire>",
 "logic": {"tier": "secondary", "demand": "refdemand", "costs": "training_costs",
           "value": "rule:w.point", "horizon": "365d"}, "provenance": […], "status": "…"}
```
- `demand` names the demand table, `costs` the costs table, both of the model (`files.data`, inline rows). The costs
  are written once, in the costs table; the demand table names them by key.
- The **costs table** has a key (a step of training, such as `<class>.lv100_105`) and one column per resource that
  some step costs, the column's id being the resource's id, `integer` or `decimal`, of dimension `amount:<resource>`;
  a step that does not use a resource has 0 there. Each row's provenance is the public cost table it comes from.
- The **demand table** has the same key and three columns: `count` (dimension `count`), how many times the reference
  state still does the step over `horizon`; `points` (`none`), the training points one step is worth; and `main`
  (`none`), the value units the step adds to the main goal later (a level that raises a repeatable main income;
  usually 0: the neutral reference state has every mode at its top tier already). The key of each row must be a row
  of the costs table (`data_reference_missing`, `row`). A row may stand for a class of steps; the grain is the
  research channel's.
- `value` is what one training point is worth, in value units (λ, from public exchange rates, with its provenance:
  data, never a preference); `horizon` (time, positive, else `value_invalid`) is the time the counts are spread over
  (365 days for a year's model).
- Each demand row is a sink that takes the row's costs for `points × value + main` value units, at most `count ×
  cycle days ÷ horizon days` times a cycle (its bound is a group of the infeasibility analysis, named by the
  objective). A pending row blocks the steady state (`rule_pending_unbounded`, `no_unknown`), as a run does; an
  external table is refused (`external_dataset`).

**Two functions**, each defined once and used both to optimise and to check (`core/flow.py`: `total_value`,
`acquisition`, `acquirers`):
- **The value V**: what the goal sinks bring over the cycle, each main goal item taken at its `value` and each
  demand row at `points × value + main`.
- **The protected acquisition A**: what the protected acquisitions (P, below) bring in of the main goal items over
  the cycle, net of what they take of them, at their values; less what an income cap on such an item that counts an
  activity of P voids of it, at that value; plus the `main` of each demand row's executions. A use of a main goal item
  (a sink, a conversion that spends it) never lowers A: the use side is compared inside V.
- **P, the protected acquisitions** (§4.1, decided mechanically): an activity is in P when all three hold:
  1. it acquires a main goal item: it produces one (more than 0 an execution) or moves into one;
  2. a limit counts it (its subject or `shared_with`), or an income cap does (its `from` lists it, or omits `from`
     while it brings the cap's resource in);
  3. each of its inputs is time. Its inputs are the resources it consumes a non-zero amount of (an amount of 0 is no
     input) and what its moves take from. An input is time when it is a resource or store with a regen that brings
     something and is not a slot (stamina, a facility's store), or a slot (see "Slots") that only activities of the
     first kind take from, so that its capacity earns main goal income alone.
  Every other activity of the first kind is a **conversion**: it spends another pool (a stock without regen, such as
  a currency or a material) or capacity it shares with other uses, and is compared inside V like any activity. It
  is never protected; a minimum of it is an instruction (#429 R-13, a player goal), not the model's.
- **The three solves** (§4.2), each exact:
  - S3 maximises V alone. Its optimum V0 is the steady state's `objective`, and its program is the one every price
    re-solve changes. An infeasible S3 is `lp_infeasible`.
  - S1 maximises A alone: A* (`acquisition`). When A has no term (no P, no `main`), A* is 0 and S2 is S3.
  - S2 maximises V with A ≥ A* (the row `floor:acquisition:0`, checked exactly as every other row): V*. V* above V0
    is `lp_numeric_check_failed` (stage `value`).
  - V0 above V* is **`objective_tier_conflict`**: by value alone the secondary goal would take what the protected
    acquisition needs, and pool prices cannot hold that priority, so the steady state is blocked (and so is the plan).
    It lists the protected activities whose part of A is smaller in the optimum of S3 than in that of S2
    (`activities`; `steps` and `caps` for a demand row's `main` and an income cap's void), and P (`protected`). The
    data (the weights and their provenance) or an instruction resolves it, never the engine.
  - V0 = V*: the lexicographic optimum is an optimum of V, and the steady state is priced from S3. An activity that
    some optimum of S3 uses and no optimum of S2 does is the warning **`objective_tier_tie`**, one per activity: by
    value it is as good as the acquisition it would take from (probed on each face, at most one execution a cycle).
    - **Complementary slackness** (PRICE-2c) spares most probes. S3's dual (see "The joint price vector") is solved and
      checked exactly first, and gives an exact optimal dual point (y, w). An activity whose dual slack there,
      s_j = (Aᵀy + w − c)_j, is above 0 in every step runs in no optimum of S3, so in none of S2 either (V* = V0, so
      S2's optima are optima of S3): it is no tie, and it is not probed. The argument: for any feasible x and dual
      feasible (y, w), c·x ≤ (Aᵀy + w)·x = y·(Ax) + w·x ≤ b·y + u·w (x ≥ 0 and s ≥ 0; y ≥ 0 where Ax ≤ b; w ≥ 0 and
      x ≤ u). At an optimum x* both ends equal V0 (strong duality, checked exactly), so Σ_j s_j·x*_j = 0, each term at
      least 0 and so 0: s_j > 0 gives x*_j = 0 in every optimum. A slack of 0 proves nothing, so only those activities
      are probed.
    - **A probe that cannot be verified** (PRICE-2c). A probe's answer above 0 holds for any exactly feasible point; an
      answer of 0 only for a certified optimum ("Exactness and failures"). A tie that its probes cannot decide exactly
      (no certified 0, or a probe whose LP fails its exact check) is the warning **`lp_probe_unverified`** (`probe`
      `tie`), never "no tie": its activity counts as a structural gap of its component (`probe_unverified`, see
      "Coverage") and the steady state stands.
    - **The faces the probes read** (PRICE-2e). The optima of S3 are probed on S3's optimal face in its
      complementary-slackness form ("S3's optimal face", below), with no row V ≥ V0; those of S2 on that form with
      A ≥ A*: V* = V0 here, so S2's optima are S3's that meet A ≥ A*, and the row V ≥ V* is not needed either. The
      same sets as before, so the same answers.
  - The least losses are taken among the lexicographic optima (A ≥ A*, V ≥ V*). That LP keeps the row V ≥ V* (PRICE-2e
    poses the probes' faces without it): `losses` reads its solution, not only its optimal value, and one LP of
    another form could stop at another of the least-loss vertices.
- **The reference state is neutral** (ruling 126 A). The steady state reads the rules and the data only: a cap's
  `reference` is its value in the neutral reference state (facility levels, stage stars), the demand and costs are
  the neutral reference demand from public cost tables, and an objective's `value` and `horizon` never read the
  account state (`state`, as every member). So the values are the same for every account; an account's line-up,
  unlocks, saturation and reward tiers belong to the layer above the model (admission facts, in-step choices, #429
  R-13, player goals, a conditional zero's acceptance scope).
- A model without an objective rule has V = 0: every price is 0.

### The steady state (`steady`)

- **Game-wide.** It reads the rules and the data only, in the reference state (a cap with a reading at its
  `reference`), never the account state. An amount, cap or limit that needs the account state is refused (`state`).
- **Its objective** is the value of its goal sinks over one cycle (V, "The objective" above), after the
  protected acquisition A is checked (S1, S2 and S3). Every stock ends the cycle with at least the stock it began
  with, and a stock with a hard or storage cap, or whose regen stops at a cap, with exactly that stock, so the cycle
  can repeat.
- **Prices** (#424 ACM-PRICE addendum 2.1 §2.2 step 3; PRICE-2b-1). A resource's price in a step is the projection
  of the dual of its balance row in that step on D*, the optimal face of S3's dual (see "The joint price vector"):
  its least value there, the exact value of one more unit, and its greatest, the exact value of one less.
  - When the two agree, the price is exact (`"1/10"`).
  - Otherwise it is the interval `{"low", "high"}` (a degenerate basis); `high` is null when one less is
    infeasible, and `low` when one more is: the cycle cannot hold it. That happens at a regen stop, whose stock
    ends the cycle as it began and loses at most what the regen brings, when the program can use no more of the
    resource and already loses all that its regen brings (its users left out as pending, say). Neither is an error.
  - **Cross-checks** (`lp_dual_disagrees`, a warning; the price stands). The change of the optimum per grain
    (`lp.grain`, 1) when that step brings one grain more of income, and one grain less, is kept in `grain`, in the
    same shape: its chords enclose the projection's exact derivatives, so the projection lies inside it (check
    `grain`, exact); it is wider where a kink lies within a grain (with income 10.5 and a use bound at 10, the
    re-solves give `[1, 3/2]` and the projection `1`). They can differ only where one grain more of income can
    overflow at a hard cap while one more unit of stock has no room. HiGHS's marginal lies inside the projection,
    within the tolerance τ (check `marginal`; see "Marginals" below).
  - **How the re-solves are found** (PRICE-2d; each is the exact optimum of S3's program with that income, the value
    a new LP of it gives, so `grain` and the check are as before). One grain more or less of income in a step moves
    only right sides of S3's program: the balance row of that step, and for a resource with a hard cap, one grain
    more also the overflow row of the step that closes the cap's window (the income it may block). So:
    1. *Proved by S3's basis.* Where S3's certified basis stays primal feasible with the moved right sides, it stays
       optimal, and the optimum moves by exactly the moves times their rows' duals: no LP (below, "How the values on
       D* are found").
    2. *Otherwise from S3.* HiGHS's instance of S3 gets only the moved row ends and goes on from S3's basis, which is
       still dual feasible (no cost changed): its dual simplex, without presolve. The basis it ends at is solved
       exactly by updating S3's basis, which is factorised once: in product form, each variable that enters replacing
       one that leaves (an eta matrix per exchange), so no new elimination is made; then certified exactly as every
       LP's basis is ("Exactness and failures"). A basis this does not certify gets the exact pivots of any LP, from a
       new elimination; so does a basis so far from S3's that the update would cost more than that. The update solves
       once with S3's factorisation for each variable that enters and applies every eta so far, so its cost grows
       with the square of their number: it stops once it has taken as long as a new rebuild takes (the mean of this
       steady state's rebuilds so far, at first twice the time S3's basis took to factorise), and no later update
       then lets more variables enter than it had. The time picks the way only: what comes of a basis is always what
       the new elimination gives at it (a vertex the update certifies is that basis's own, which the elimination
       certifies with no pivot).
    3. *A new LP*, as before PRICE-2d, where HiGHS does not end optimal there (one grain more or less is infeasible,
       say: a new LP decides that, as before), where step 2 gives no certified vertex, or where the income would move
       more than right sides (a store's bound on lost production, or what a move under a read cap takes; no resource
       has one).
    The vertex of step 2 is checked exactly against every bound and row it changes (those holding a variable whose
    value differs from S3's, and the moved rows); every other bound and row is S3's, with S3's values, which S3's own
    exact check passed. A cap's or a limit's price (`rule_prices`) is a new LP for each re-solve.
  - Each cap with a value (a `reference` counts as one; an income cap too) that the program reads and each limit
    (`rule_prices`) is priced by re-solves, with its value one grain higher and one lower: exact when the two agree, an
    interval otherwise. A relaxed rule's value is its value per period, so its price is the cycle's gain per unit of
    it. Every re-solve is of S3, V alone; a price is in value units, and the numeraire, which holds nothing, has none.
- **The status of each price** (`price_status`): resource to `{status, reasons}`, the status and the reasons of its
  static component (see "Coverage" below): `excluded_pending`, `no_steady_supply`, `objective_tier_tie` and
  `probe_unverified` (PRICE-2c; never for a forcing cost alone at the pivot cap, see "Coverage"), the structural gaps
  the component holds, and `inputs`, a rule, row or reading of the component is provisional, depends on
  an unknown it leaves unresolved, or names an unknown. A confirmed price has no reason. The graph output
  `price:<resource>` shows its entry (see "The joint price vector" below).
- **Activity values** per step: what one execution produces less what it consumes, at that step's prices, in value
  units. Where a price is an interval, so is the value, and an unbounded end is null. An activity that moves out
  of or into a store has no value (null): what it moves depends on what the store holds.
- **The joint price vector and the activity judgements** (`joint`): see "The joint price vector" below.
- **Losses** over one cycle: per resource with a hard cap its `overflow`, and per store with a storage cap and per
  resource whose regen stops at a cap its `lost_production`. They are the least among the lexicographic optima (A ≥
  A*, V ≥ V*), from a further solve.
- **The tiers**: `objective` is V0 (= V*), `acquisition` A*, and `protected` and `conversions` the activities that
  acquire a main goal item, in P and not, by id, each `{activity, goals, bounds, inputs, spends}`: the main goal items
  it brings in, the limits and income caps that count it, its inputs and of them those that are not time (empty for
  P). A protected activity has a bound and spends nothing. The research channel checks this list against the guide.
- **Marginals.** HiGHS's marginals of the same rows are kept in `marginals`, as a cross-check only, each made a
  fraction by `limit_denominator(lp.max_denominator)`. A marginal m outside its price's interval by more than the
  tolerance τ is the warning `lp_dual_disagrees` (check `marginal`); the price stands. m agrees with an end p of the
  interval when |m − p| ≤ τ · max(1, |p|), with τ = 1e-7 (`MARGINAL_TOLERANCE` in `core/flow.py`), HiGHS's default
  dual feasibility tolerance: a marginal is a float, and an exact price can have a denominator far above
  `lp.max_denominator` (numbers with four decimals give some near 6e28), so the two never agree exactly. Only this
  comparison of a float with an exact price has a tolerance: the check `grain`, of two exact fractions, and every
  exactness check stay exact. A storage cap's marginal also counts the moves it bounds, whose coefficient it is, and a
  cap's the regen stops at it.

### The joint price vector (`joint`; #424 ACM-PRICE addendum 2.1 §2, ruling 127 iii; PRICE-2b-1)

The Runtime adds the pools a task touches before it rounds once, so the prices it is given must be the coordinates of
one dual optimal point, never a pick per pool: with V = min(A, B, C), each pool's interval is [0, 1], their midpoints
(1/2, 1/2, 1/2) value a set at 3/2, and the joint vector (1/3, 1/3, 1/3) at its 1.

- **The dual**, generated from the rows of S3's program, never written by hand: a variable per row (non-negative for
  an at-most; free for an equality, held as the difference of two non-negative ones, `y+` less `y-`), a non-negative
  one per variable with an upper bound, a row per column (Σ_i A_ij·y_i + w_j ≥ c_j), and the cost Σ rhs·y + Σ u·w,
  minimised. D*, its optimal face, is the dual's points at the strong-duality row `duality:face:0`: the cost equals V0.
  The least cost, solved and checked exactly, must be V0 exactly. Every LP on D* is solved on its
  complementary-slackness form, which needs no strong-duality row (below; the selection too since PRICE-2e), and every
  solution there is checked exactly against every row and bound of that form; the joint vector also at the
  strong-duality row, exactly. Any of these failing is `lp_numeric_check_failed` (stage `dual`); so is an LP on D* that
  HiGHS finds infeasible on both its tries although the exact point the solve holds for it meets it, and one that point
  does not meet is `lp_invariant_broken` (#430; "Exactness and failures", "Other failures"). Each blocks the steady
  state, so that no price is exportable without the whole vector (§2.6), and with it the plan.
- **The projection.** A pool's coordinate π_r is the mean over the cycle of its balance rows' duals (the average
  price: an activity's value is linear in the prices, so its value at the mean is the mean of its values per step).
  Its `interval` is π_r's least and greatest value on D*, an unbounded end null: these replace the re-solves as the
  price's interval.
- **How the values on D* are found** (PRICE-2c; every result is the same, exactly, only fewer and smaller LPs are
  solved):
  - *Proved by S3's basis.* One solve with S3's certified basis, factorised once for all of them (PRICE-2d), gives how
    its basic variables move when the step brings more or less income. Where one grain more (or less) leaves them
    within their bounds, the basis stays optimal (its dual feasibility does not read the right sides), so the optimum
    moves by exactly one grain times the balance row's dual in that basis (and for a resource with a hard cap, whose
    one grain more also moves an overflow row, times the sum of the two rows' duals; PRICE-2d): that chord needs no
    re-solve. For a resource without a hard cap, where a little more (or less) does, the optimum is linear on that
    side with that slope, its derivative there: the projection's `low` (or `high`) needs no LP.
  - *Pinned by the chords.* With f(δ) the optimum when a step brings δ more of a resource (its balance row's right
    side raised by δ, nothing else), f is concave; its right and left derivatives are the projection's `low` and
    `high`, and its chords enclose them: (f(g) − f(0))/g ≤ `low` ≤ `high` ≤ (f(0) − f(−g))/g. So when the re-solves at
    plus and minus one grain (`grain`) both exist and agree, the projection is exactly that value and no LP on D* is
    solved for it. A resource with a hard cap never takes this way (one grain more also raises what may overflow, a
    second right side).
  - *Constant on D*.* A pool whose projection is exact in every step has its one mean as its `interval`, and an
    activity whose value reads only such pools has its one value as its `range`: no LP.
  - *D* in the complementary-slackness form.* The other projections, intervals and ranges, and the forcing costs, are
    solved on the optimal face written without the strong-duality row: the dual's rows and variables with, for an
    exact optimum x* of the primal, the dual of each at-most row x* leaves slack fixed at 0, the `w` of each variable
    below its upper bound fixed at 0, and the dual row of each variable above 0 an equality. A dual feasible point is
    optimal exactly when it is complementary to one primal optimum, so this is the face itself; HiGHS solves on it far
    faster than on the face with its dense cost row (on a large model, one such LP took minutes). x* is S3's optimum
    (exactly optimal once the strong-duality check has found a dual point of its cost), and for a forcing cost an
    optimum of S3 that runs the activity its `most` (its `most` probe's solution, or S3's when complementary
    slackness gave `most` 0). Since PRICE-2e the selection and its exact check are solved on it too, with the rows that
    fix the coordinates so far: on a large model, the face with its strong-duality row held one withheld pool's LP of
    the selection for over 30 minutes. In the dual's own terms these are its complementary-slackness conditions with
    x*, the dual of its dual: a dual variable whose reduced cost (its primal row's slack b_i − a_i·x*, or for a `w` its
    bound's slack u_j − x*_j) is above 0 sits at 0, and a dual row whose own dual x*_j is above 0 is tight.
  - *S3's optimal face* (PRICE-2e), where `most` and the ties are probed, is written the same way from the dual side,
    without the row V ≥ V0 (the dense row of every term of the objective): with the exact optimal dual point (y*, w*)
    of the strong-duality check, each column whose dual slack s_j = (Aᵀy* + w* − c)_j is above 0 fixed at its lower
    bound 0, each variable with an upper bound whose `w`, that bound's dual, is above 0 fixed at its upper bound, and
    each at-most row whose dual y_i is above 0 an equality. For any feasible x, c·x = b·y* + u·w* − Σ_i y_i·(b_i −
    a_i·x) − Σ_j w_j·(u_j − x_j) − Σ_j s_j·x_j (the sum over the at-most rows; an equality's slack is 0 whatever its
    free dual), and b·y* + u·w* = V0; each product is of two factors at least 0, so x is optimal exactly when every
    one is 0: the fixed bounds and the equalities above. In reduced-cost terms (d_j = c_j − (Aᵀy*)_j = w_j − s_j, a
    maximum), a variable whose reduced cost is not 0 sits at the bound it names: below 0 at its lower bound, above 0 at
    its upper. A bounded variable with both duals above 0 would be asked to sit at 0 and at its upper bound; S3's
    optimum meets every condition, so that happens only when the upper bound is 0. The same set as with the row V ≥ V0,
    so every probe's value is the same.
  - *Warm starts.* Consecutive LPs on the same rows that differ only in their objective (those above) are given to
    the HiGHS instance that solved the previous one, with the objective changed: HiGHS's primal simplex goes on from
    the basis it ended at, without presolve. Since PRICE-2e each face has its instance (D*, and S3's optimal face for
    the `most` probes, whose LPs alternate with the ranges); the selection adds a row per coordinate it fixes, given to
    the instance as a new basic row, and fixes each pool at the extreme the last LP found, which its solution meets;
    and the first `most` probe, and each tie probe that S3's optimum meets, starts from S3's basis (S3's vertex lies on
    the face). Only where HiGHS starts differs; each LP's exact vertex and certificate are its own ("Exactness and
    failures").
- **The selection**, each step an exact LP on D* and what is fixed so far, in this order:
  1. a pool bounded below only (`high` null: one less is infeasible) that a main goal values (its own `objective` of
     tier `main`): fixed at its least value, the value of one more (its goal's weight), by id; `by` `one_more`;
  2. the lexicographic max-min over K: each pool of a bounded interval (`low` < `high`), at the normalised distance
     min(π − low, high − π) ÷ (high − low) from its ends; and each activity that no optimum of S3 runs and whose value
     f (what it produces less what it consumes, at π) reaches 0 on D* and no higher, from a finite least value m, at
     (0 − f) ÷ (0 − m). A stage maximises the level t that every free coordinate reaches; each coordinate that is at t
     in every optimum of the stage (the most it reaches while the others reach t is t) is fixed at its value there,
     and the next stage goes on with the rest. Each stage fixes at least one. The stages are `max_min`, each `{level,
     fixed}`, the fixed coordinates by id: `price:<pool>` and `activity_value:<activity>`; a pool fixed here has `by`
     `max_min`. So a pool's coordinate is its interval's midpoint when that point is jointly feasible and makes no
     activity outside the optima read 0, and an activity that no optimum runs reads strictly below 0: a value of 0 is
     then only an optimum's marginal activity;
  3. a pool whose two ends agree has that value; `by` `exact`;

  and last, each pool still free, which the selection withholds (`withheld`, below), by id: at its least value on
  the face left (`one_more`), else at its greatest (`one_less`), else, unbounded both ways, at 0 (`zero`). It is free
  through the max-min, so a coordinate that is not exported never moves one that is (the design leaves a pool bounded
  below only and valued by no goal free in the same way). The vector is then checked exactly as a point of D*: an
  exactly checked solution of D*'s complementary-slackness form with every coordinate fixed, whose cost is V0 exactly
  at the strong-duality row. It is independent of the dual point HiGHS returns: each step is an LP's optimal value.
- **`withheld`**: null, or why the selection gives no exportable price:
  - `{"reason": "no_steady_supply"}`: one less unit is infeasible (`high` null) and no main goal values the pool: it
    has no steady supply, a structural gap (§3.1);
  - `{"reason": "no_room", ["regen", "stop"], ["cap"], "excluded"}`: one more unit is infeasible (`low` null): nothing
    in the cycle can take it. Its coordinate is fixed last, at its greatest value on the face left, the value of one
    less unit (finite: one less only loses less), mirroring step 1. It names what bounds the pool: its regen stop (`regen`, the regen; `stop`,
    the cap it stops at) and its hard cap (`cap`), and the pending flows left out that take from it (`excluded`, by
    id). This is the regen stop whose only users are left out as pending (`low` null, `high` 0); the plan still
    refuses a regen stop (`while`), so it never reads a price without a low end.
- **The activity judgements** (`activities`), per activity of the program:
  - `value`: f at the vector; `range`: f's least and greatest value on D* (exact, or `{low, high}` with a null for
    an unbounded end); both null for an activity that moves out of or into a store (what it moves depends on what the
    store holds);
  - `most`: the most an optimum of S3 runs it over the cycle (null when unbounded); `in_optimum`: whether that is
    above 0;
  - `forcing_cost`: the loss per execution of running it more than `most`, the greatest dual of the row "its
    executions over the cycle at least `most`" on the optimal face of S3 with that row; `input_bound`: true when that
    dual is unbounded, so nothing is left in the cycle to run it again (`forcing_cost` null; a matter of timing only).
    An unbounded `most` costs nothing more: 0. A positive cost means one more execution crowds out a better use or
    makes what is already saturated: such an activity is no zero-band realization (addendum 2.1 §7).
  - `most` needs no probe for an activity whose dual slack at the exact optimal dual point of S3 is above 0 in every
    step: by complementary slackness (see "The objective", the three solves) no optimum runs it, so `most` is 0 and
    `in_optimum` false (PRICE-2c);
  - `unverified` (PRICE-2c): the judgements whose probe could not be verified exactly, in this order: `most`, `range`,
    `forcing_cost` (empty when every one is). `most` needs a certified optimum of its LP, and `range` and `forcing_cost`
    a certified optimum or HiGHS's unbounded status of each of theirs ("Exactness and failures"). An unverified
    judgement is null, never guessed: `most` with `in_optimum`, `range`, and `forcing_cost` with `input_bound`;
    `forcing_cost` reads `most`, so it is unverified with it. Each unverified probe is the warning
    `lp_probe_unverified` (`probe` `most`, `range` or `forcing_cost`; none of its own for a `forcing_cost` that only
    `most` leaves unverified). An activity whose `most` or `range` is unverified is left out of K (whether an optimum
    runs it is not known). The component of an activity with an unverified probe counts as a structural gap
    (`probe_unverified`, see "Coverage"), but not for a forcing cost alone that the pivot cap left unverified, which no
    price reads (see "Coverage", "A forcing cost alone is no gap"). The joint price vector itself is never relaxed: the
    dual, the projections and the selection still block when they fail.
- **The graph outputs** `price:<resource>` and the diagnostic `activity_value:<activity>` (#424 ACM-PRICE 4.1): each
  resource's and each activity's entry of `joint`, a price with its own `status` and `reasons` (its entry of
  `price_status`: its static component's, see "Coverage" below), an activity's value with the steady state's
  `status`, and `per_account` false. `explain` prints their provenance; nothing binds or exports an activity's value.
  They are blocked exactly when the steady state is. `export prices` writes the prices, with their acceptances, into
  `out/prices.json` (PRICE-4a, see "`acmodel export prices`").

### Coverage (`coverage`; #424 ACM-PRICE addendum 2.1 §3.1–§3.3 and §3.7, the design's §4.6; PRICE-2b-2)

The coverage section of the steady state lets the research channel and the operator read whether a game's business
coverage is complete (addendum 2.1 §3.6): no structural gap, every pool a business rule touches covered or verified
zero, and every estimate accepted (that last part, and the report in `out/prices.json` and `bindings check`'s
`data.coverage`, are PRICE-4's). The code is `src/acmodel/check/coverage.py` (the static judgement, which
`acmodel check` reads too) and `src/acmodel/core/coverage.py` (the section).

**The static judgement.** From the rules and the data only: no value is computed and nothing is solved. An amount counts
unless it is written as the number 0 (`"0"`); what any other expression comes to only the run knows, so it counts.
- **Uses.** An activity, the subject of an active flow that no gate of origin `person` keeps out (real payment, never in
  the economy), takes from what it consumes and what its moves take from, and brings in what it produces and what its
  moves bring into.
- **Covered** (§3.1): a pool reaches a goal sink through activities when any one holds: it has its own goal term (a main
  objective; `goal`); it has a place in the costs table (a demand row of the secondary objective takes a non-zero amount
  of it; `costs`); or an activity takes it and brings in a covered pool other than itself (`use`). A pool declared zero
  (`no_use`) never covers what leads to it: a use that leads only to declared zeros is no use (§3.2).
- **No steady supply** (§3.3): a pool that an activity or a demand row takes, that no regen (of an amount not written as
  0 or less) and no activity brings in, and that has no goal term of its own: one grain less of it would be infeasible.
- **Static components** (the design's §4.6): the connected components of the flow graph. Its nodes are the resources,
  stores and activities, and the goal sinks: each main objective, and the secondary objective. Its edges are the amounts
  of the flows (each activity to what it takes from and brings in), the activities a cap blocks (`block_income_from`) or
  counts (an income cap's `from`), a limit's `shared_with`, each main objective to its resource and the secondary
  objective to the resources its demand rows take. Each rule the economy reads belongs to the node it is about: a flow
  and its gates to the activity, a regen, cap or limit to its subject, an objective and the rows of its tables to its
  sink. A component is named by its first member in id order.

**Structural gaps** (§3.3). A component that holds one is a structural gap as a whole, for each it holds:
`excluded_pending` (an activity the steady state left out, see "Pending flows"), `no_steady_supply` (a pool without a
steady supply), `objective_tier_tie` (an activity of the warning `objective_tier_tie`) and `probe_unverified` (an
activity of the warning `lp_probe_unverified`: whether it is a tie, or a judgement of it, could not be verified exactly,
PRICE-2c; conservative, never read as no tie; never for a forcing cost alone at the pivot cap, below). Its prices are
computed and shown, provisional, and are not exportable (PRICE-4 writes `pending`). A component with no edge to a gap
keeps its own class and status. Two gaps of §3.3 have no place here: an `objective_tier_conflict` blocks the whole
steady state (and with it this section), and a pool brought only within an activity window cannot be written yet (no
flow is tied to a window before ACM-PRICE-E), so it is not in the model.

**A forcing cost alone is no gap** (#424 PROBE-GAP). The warning `lp_probe_unverified` of probe `forcing_cost` with
reason `pivot_cap` does not make its activity `probe_unverified` when the activity has no other `lp_probe_unverified`:
its `most` is certified (a forcing cost is probed only then; an unverified `most` leaves the forcing cost unverified
without a warning of its own, and is a gap itself), and its `range` and its tie were verified or not probed, so its
entry of `joint.activities` lists `unverified` `["forcing_cost"]` and nothing else. Nothing the steady state prices
reads a forcing cost: each is solved from its own LP after the joint price vector is fixed and checked, and is shown
only in `joint.activities` (`forcing_cost`, `input_bound`) and the diagnostic `activity_value:<activity>`; the prices
per step (`prices`), `grain`, `rule_prices`, `activity_values`, the projections, the selection and the vector come
before it, and the vector of the impact assessment computes none ("The joint price vector";
`src/acmodel/core/flow.py`, `_Solver.joint`). So such a probe leaves every price, interval and coordinate as a
verified one would: it adds nothing to `gaps`, it is no reason of `price_status`, and the component keeps the class
and the status its other items give it. It is still reported: the warning stands, and `forcing_cost` and
`input_bound` stay null with `forcing_cost` listed in `unverified`, never guessed. Everything else is as before: a
tie, a `most` or a `range` that is unverified, and a forcing cost unverified for another reason, make their activity
`probe_unverified`; `objective_tier_tie`, `excluded_pending` and `no_steady_supply` are gaps; `lp_dual_disagrees`, a
cross-check, is still none.

The tool's version is not changed for this (`acmodel.__version__`, `versions.tool`): every price's provenance document
holds it, so moving it would move the `binds` of every price of every game, and void every `accept_provisional`, where
no price changed. The `economy` kind's evaluator version moves instead (11, `src/acmodel/cache/keys.py`;
`contracts/cli.md`, "Cache"), which no document holds, so the cache solves each steady state again. Where a steady
state held such a warning, only its `coverage` and `price_status` (and the status they give it) change, so only the
provenance documents and the `binds` of the prices of those components change. The evaluator digest's `source` moves
with the code, as for every change of it, so `--reuse-assessment` takes no earlier assessment over (PRICE-REUSE).

**The status of a price** is that of its static component: the worst status of the items of the component the steady
state read (amounts, regen members, caps and limits, objective members, demand and costs rows, gates), each with the
status of everything its value read. It is provisional (`inputs`) when one of them is provisional or depends on an
unknown it leaves unresolved, or when a rule of the component, or a rule its expressions reach, names an unknown in its
`unknowns`, whatever its own status; and when the component is a structural gap. A pending flow the steady state left
out counts as `excluded_pending` only. So two components with no edge between them have their own statuses: one may be
confirmed while the other is provisional.

**The class of a pool** (§3.1), each resource that is not a slot:

| `class` | When | `reasons` |
|---|---|---|
| `verified_zero` | declared zero, and the static check found the declaration sound (`no_use_contradicted`, `no_use_condition_incomplete`) | `no_use`; `no_use` names the rule, and `status` is its status |
| `structural_gap` | otherwise, when its component is a structural gap | the component's gaps |
| `covered` | otherwise, when it is covered; `status` provisional means covered with estimates | its grounds: `goal`, `costs`, `use` |
| `unknown` | anything else | `not_covered`, and `zero_uses` when uses of it lead only to declared zeros |

**The section** (`coverage`):
- `pools`: pool to `{class, status, reasons, component}` (and `no_use` for a verified zero);
- `components`: component to `{members, status, gap, gaps, reasons}`, for each component that holds a resource: its
  members by id; `gap`, whether it is a structural gap; `gaps`, each gap it holds to its activities or pools, by id; and
  the reasons of its status, the gaps in the order above, then `inputs`;
- `counts`: the pools of each class, and `with_estimates`, the covered ones whose status is provisional;
- `estimates`: each provisional derive the steady state read, through any node, by id: `{rule, value, estimate}`, its
  point value and its `estimate` as written (null when it has none), so that the research channel can verify the
  estimates of its step 3.

What PRICE-4a builds on it (see "`acmodel export prices`" and "`acmodel bindings check`"): a verified zero is exported only
with its acceptance and `scope`; a pool of `schedule.json` that the model lacks is unknown; and a provisional derive
under `estimates` without an `estimate` is `estimate_missing`. Left for later: a covered pool whose price is 0 naming the
constraint that makes it 0 (an LP fact).

### The plan (`plan`)

- **One account.** Each resource and store opens at its reading in the state. One that declares no reading needs
  none when nothing can lower or cap its stock: it opens at 0 and is listed in `unread`. Otherwise a missing reading
  is `state_reading_missing`.
- **Its horizon** is `economy.plan_horizon` steps (7). It starts at a reset of every day and week period and in the
  first step of every regen with a longer `every`; a month and a `days` period are relaxed over the horizon (see
  "Time"). A limit's and an income cap's first window is whole, because the state holds no counts yet.
- **Counts are integers**; moved amounts and stocks need not be.
- **Read caps.** A `soft_read` cap blocks, in each step, the collections (moves that take what a store holds) of the
  activities it lists, unless the step opens at least one grain below the cap's reading. So a collection is blocked at
  or above the read cap.
  - An indicator per step does this; the hard cap of the resource bounds it, and a resource without one is refused
    (`unbounded_stock`).
  - Any other income of the listed activities is refused (`income`).
- **Its objective** is the value of what the stocks gain over the horizon, maximised. Each resource counts at the
  steady state's re-solved price (`grain`) for the step the plan ends in: the low end of an interval, the value of one
  more unit of income. A store's stock counts nothing at the end.
- **The MILP** is solved within `search.milp_node_limit` nodes and a relative gap of 0, and never against a time limit.
  - A plan that the limit stops before it is proven optimal is shown with `proven: false`, with the warning
    `search_budget_exhausted`.
  - With no feasible plan at all, the plan is blocked (`lp_solve_failed`, `no_solution`).
- **It needs the steady state.** What blocks the steady state blocks the plan.

### Exactness and failures

- **Exact solutions.** Every solution is made exact before it is used.
  - **An LP's, from HiGHS's basis** (PRICE-2c; `src/acmodel/core/exact.py`). HiGHS is called through the bindings
    scipy bundles (`scipy.optimize._highspy`, the module `linprog` calls, with `linprog`'s model and options), so that
    its column and row basis statuses are read with its solution. The basis is defined by those statuses, never by
    values close to a bound: each nonbasic column is fixed at the bound its status names, each nonbasic row is tight at
    the end its status names, and the basic variables (columns, and the rows' logical variables r = a·x) are solved
    exactly in fractions from the basis system B·z_B = −N·z_N (a sparse elimination), and the row duals from
    Bᵀ·y = c_B (since PRICE-2e from the same elimination, recorded and applied transposed: one system's solution each,
    the same as two eliminations give). The basis is **certified** when it is exactly optimal: every basic variable within its bounds, and the
    reduced cost of every nonbasic one of the sign of a maximum (at most 0 where it could rise, at least 0 where it
    could fall). Its vertex is then the exact optimum, whatever HiGHS's tolerances (1e-7) let pass.
  - **The pivoting fallback.** A basis that is not exactly optimal gets at most `lp.max_pivots` (20) exact simplex
    pivots, each with Bland's rule (the least index enters, and leaves among ties) and every quantity re-solved from the
    new basis: a primal step when the basis is primal feasible, a dual step when it is dual feasible. A basis that is
    neither, singular, invalid (not one basic variable per row, or a nonbasic one at an end that is unbounded), or not
    optimal after the cap is not certified.
  - **A re-solve of S3 at ±grain** (PRICE-2d; "How the re-solves are found"). Its program differs from S3's only in
    some right sides, so its basis is solved by updating S3's factorised basis (product form of the inverse: B'⁻¹ =
    E_k ⋯ E_1·B⁻¹, one eta matrix per variable that enters, each replacing the least leaving one whose entry in its
    column's solve is not 0; none is singular): the basic values E·(z_B + B⁻¹·Δv) and the duals y + B⁻ᵀ·Δu, from the
    change Δv of the nonbasic part of the right side and the change Δu of the basic costs. The certificate is the
    same, exactly. A basis it does not certify, or one too far from S3's for the update to cost less than a new
    elimination (the update stops once it has taken as long as one), takes the pivoting fallback from a new
    elimination. A re-solve HiGHS does not end optimal is a new LP, as before.
  - **Otherwise** (no valid basis, no certificate, and every MILP): the variables HiGHS leaves at a bound, and the
    integer ones rounded, are fixed, and the rows they leave tight are solved exactly for the others; when those rows
    do not determine them, each value is converted with `limit_denominator(lp.max_denominator)` instead. Such a solution
    is feasible once checked, but not certified optimal.
  - The result is checked exactly against every bound, integrality and row; what breaks one is
    `lp_numeric_check_failed`. Objectives, prices and losses come only from these fractions.
  - So is every solution on the steady state's dual, against every row and bound of D*'s complementary-slackness form
    (which holds the dual rows), the joint vector also at the strong-duality row, and the dual's least cost must be V0
    exactly (stage `dual`; "The joint price vector").
  - **Probes** (PRICE-2c): a per-activity probe (a tie, `most`, `range`, `forcing_cost`) whose answer needs an optimum
    reads it only from a certified one; an answer above 0 of a tie probe holds for any exactly feasible point. A probe
    that is not verified, or whose LP fails (`lp_numeric_check_failed`, `lp_solve_failed`), is `lp_probe_unverified`, a
    warning, and never blocks the steady state; its activity is a structural gap of its component (`probe_unverified`),
    but for a `forcing_cost` probe at the pivot cap that is its activity's only unverified probe, which no price reads
    (see "Coverage", PROBE-GAP). Every other solve (S3, S1, S2, the least losses, the price re-solves, the dual and every
    step of the joint price vector) blocks as before when its check fails.
- **Infeasible.** An infeasible program is `lp_infeasible`. It names a minimal set of conflicting groups: each regen,
  cap, limit and read cap is a group, and in a plan each opening stock. They are dropped in turn, in id order, and
  each stays dropped while the rest is still infeasible. A group whose check cannot be decided is kept and listed in
  `unchecked`.
- **Other failures.** An unbounded program, or another status HiGHS ends with after a second try without presolve, is
  `lp_solve_failed`.
  - **An LP on D* that HiGHS finds infeasible** (#430) is a numerical failure, never "infeasible": every LP on D* (a
    projection's end, a pool's interval, each step of the selection and its withheld pools, each stage and probe of the
    max-min, the vector's exact check; stage `dual`) has a solution by construction, an exact point the solve already
    holds: the dual point of the strong-duality check, which meets D*'s complementary-slackness form, and then the
    solution of the LP that found the value of the selection's last fixing row, which meets that row and every one
    before it (with the max-min's level at 0 in its first stage, each coordinate's function lying within its range on
    D*; a stage's optimum, with a probe's distance at the stage's level, for its probes and the next stage). HiGHS's
    answer that it is infeasible is followed by a second try, from scratch and without presolve. When HiGHS finds it
    infeasible again, the point is checked exactly against every bound and row of the LP: it meets them all,
    `lp_numeric_check_failed` (`constraint` `solver_status`, `found` 2, `bound` =0); it breaks one, the LP is not the
    one the solve meant to build, `lp_invariant_broken`, at the first bound or row it breaks. Each names the LP's
    `step` (`projection`, `interval`, `selection`, `max_min`, `check`), HiGHS's text of its second answer (`raw_text`)
    and that HiGHS ran it twice (`tries`). Where the solve holds no such point (a pool fixed at 0, unbounded both ways,
    which no LP's solution reached, until the next LP's solution), it is `lp_solve_failed` (status 2) with the same
    three. No tolerance is widened and no pass is left out of the assessment: each blocks as before. The certificate's
    LPs ("The certificate") are solved on D* too, but are none of these: a failure of one is read as its item 8 reads
    it, refusing the certificate so that the pass is solved, and never blocks (#430 C-2a-2, 11-28).
  - Every other program takes HiGHS's infeasible as its answer, with no second try, as before: the model's own S3
    (the **Infeasible** line above), S1 and S2, the least losses, a price re-solve, the dual's least cost and the
    probes.
  - **Second tries are counted** (#430 C-2a). Each second try above, from scratch and without presolve, of an LP that
    HiGHS first found infeasible on D* (`again_infeasible`) or ended with a status that is none of optimal, infeasible
    and unbounded (`again_other`), is counted where it ran: in the `lps` of the stage, in the pass's `timing_ms` or in
    `steady_timing_ms` ("Timing", "The steady state's timing"). A second try that HiGHS answers is no failure: its
    answer is made exact and checked as any other, so it warns of nothing and is only counted. One it does not answer
    is the error above, as before.
  - `lp_solve_failed` names the solve on the dual it comes from (`step`: `least_cost` for the dual's least cost, or
    the LP on D*'s), and for status 2 HiGHS's text (`raw_text`), as it already did for every other status.

### Output

`data` holds `path`, `model_id`, `state`, `run_id` and `work`, as `run` does, and `steady` and `plan`. Each of the
two has `status` and `per_account`; a blocked one has only `status`.
- **`steady`:** `cycle` (`steps`, `step_seconds`), `objective`, `acquisition`, `protected`, `conversions`, `prices`
  (resource to its price per step), `rule_prices`, `activity_values` (activity to its value per step, or null),
  `joint` (`prices`: resource to `{value, interval, by, withheld}`; `max_min`: a list of `{level, fixed}`;
  `activities`: activity to `{value, range, in_optimum, most, forcing_cost, input_bound, unverified}`), `losses` (`overflow`,
  `lost_production`), `grain` (`prices`: resource to its re-solved price per step), `marginals` (`prices`,
  `rule_prices`), `excluded`, `relaxed` (a list of `{rule, per, days, value}`, by rule), `excluded_pending` (a list
  of `{flow, activity, unknowns}`, by flow), `price_status` and `coverage` (see "Coverage").
- **`plan`:** `steps`, `proven`, `objective`, `counts` (activity to its count per step), `moved` (collection to its
  amount per step), `end` (the final stocks), `unread`, `excluded` and `relaxed`.
- With `--steady-only` (`contracts/cli.md`), `data` holds `steady` and no `plan`: the plan is not computed, and none
  of its errors is reported.
- With `--steady-only --quick`, `data` holds `quick`, and neither `steady` nor `plan` (see "The quick look").

A number is a string holding an exact rational. The errors name the outputs they block in `needed_by`:
`economy:steady` and `economy:plan` (the graph outputs `price:` and `activity_value:` are blocked with the steady
state), and with `--quick` `economy:quick`. The warnings are those of the solves.

### The quick look

`economy --steady-only --quick` is **for iteration only**, while a model is being written: it answers what an edit did to
the coverage, V0, A\*, conflicts and ties in a fraction of the time. **Acceptance reads the full run, never this.**

It builds the steady state's program as `--steady-only` does, runs the three solves (S3 with its checked dual, S1, S2 and
the tie probes) and the least losses, and stops before the re-solves at ±grain, the projections, the prices of the
rules, the activities' values and the joint vector.

`data.quick` holds:
- `status`: `quick`. A blocked one holds only `status`, `blocked`, as `steady` does, with the same errors, needed by
  `economy:quick`;
- `objective`, `acquisition`, `protected`, `conversions`, `losses`, `excluded` and `relaxed`, as `steady` writes them;
- `dual_prices`, resource to one exact rational per step: the dual on its balance row at the exact optimal dual point of
  S3 that the strong-duality check found, the same point `steady` reads as `dual`. **This is one optimal dual, neither
  the joint selection (`joint.prices`) nor a price interval (`prices`).** It lies inside that step's interval of `prices`;
  where the interval is wide, which point it is depends on the solver's path, so a change in it alone says nothing;
- `coverage`, as in `steady` (see "Coverage"), from what these solves know;
- `coverage_unknown`, the reasons they cannot rule out: `["probe_unverified"]`. A `probe_unverified` in `coverage` holds
  (from a tie probe); one that is absent may still come from the judgements' probes (`most`, the range, a forcing cost
  unverified for another reason than the pivot cap; a forcing cost alone at the pivot cap makes none, see "Coverage")
  in the full run, and turn a component into a structural gap with its prices provisional.

The warnings are `objective_tier_tie` and the tie probes' `lp_probe_unverified`; the later stages' are not run.

**It can never be taken for a steady state.** It is its own cache node (`economy:quick`) under its own key and its own
run id. It neither fills nor reuses the node `economy:steady`, so a later full run computes that node as if it had never
run. No other node, `explain`, export, binding or acceptance reads it. It has the `economy` kind, so it shares that
kind's evaluator version, and it adds no version: the full run's output is unchanged.

## Outputs: provenance, `explain`, `thresholds.json`, the tables and the scoring documents

**Where they are written** (#424, 2026-11-09). The exports (`export values` too, #464 W1, and `export valuations`, #466 W3) and `bindings apply` write into the model folder (and
`export tables` into its `--repo`), and the shared trees go under `paths.state_root`. None of these may be a Runtime
install root or lie inside one: a model folder or repository that does is refused before anything is computed
(`location_refused`), and such a state root is `config_invalid` (`runtime_install_root`) when the configuration is
read (cli.md, "Never in a Runtime install root").

### Provenance (`acmodel.provenance.v1`)

The provenance document of one output holds what its value rests on (#424 design 6.4). It is assembled from
what each node of the graph read while it was evaluated. So it names exactly what the value used: one branch
of an `if`, the row a `lookup` found, every row of a set.

| Member | Value |
|---|---|
| `schema_version` | `acmodel.provenance.v1` |
| `model_id` | the model's id |
| `output` | `rule:<id>`, `general_logic:<id>` or `threshold:<id>`; or an output of the economy's steady state, `price:<resource>` or `activity_value:<activity>` (PRICE-2b-1); or `value:<id>`, a value of `export values` (#464 W1); or `valuation:<pool>`, a pool's valuation of `export valuations` (#466 W3) |
| `result` | the output as `run` shows it (a rule without its `general_logic`, which is an output of its own) |
| `versions` | `rules`: the sha256 over `model.json`, `sources.json` and the rule files; `data`: over the data files; `tool`: the tool version. Each file counts as `[path, document]`, sorted by path. A hash is over canonical JSON: sorted keys, no whitespace, UTF-8. |
| `nodes` | node id to node; the tree is rooted at `output` |
| [`shared`] | only in a price's provenance file that `export prices` writes (PRICE-4a2): the trees the document reads but does not hold, each root's id (`economy:steady`) to the sha256 of the canonical JSON (JCS, `export/jcs.py`) of its tree document (below); `nodes` then holds the document's own nodes only |
| [`acceptance`] | only for a provisional output that `acceptances` of exports.json accepts: `file` (`exports.json`), `ref` (its entry, `/acceptances/<index>`), `sha256` of the entry and its `accept_provisional` |
| [`acceptances`] | only in a value's provenance file (#464 W1) that rests on acceptances: each `{output, ref, until}`, of a quantity (`rule:<id>`) or of a price (`price:<pool>`), sorted by `output`; and in a valuation's (#466 W3), of its price |

**A shared tree** (`acmodel.provenance.tree.v1`, PRICE-4a2). Every price reads the steady state whole, so its tree is
the bulk of each price's provenance (about a megabyte for the smallest real model, the same in every price's document).
`export prices` keeps it once, as a document of its own: `schema_version`, `model_id`, `root` (`economy:steady`),
`versions` (as above) and `nodes` (every node of the tree rooted at `root`, as above). It is kept under the state root
only (`paths.state_root`, `provenance/<model_id>/<sha256>.json`, by its digest), never in the model folder: a
repository holds the digest, and the versions it is computed from (`out/prices.json`, `shared`), and `acmodel verify
prices` computes it again. A price's document with each shared tree's nodes put into its `nodes`, and without `shared`,
is the document `explain` prints.

An acceptance that names no output of the model is `rule_reference_missing` (`expected` `output`), and a second
one of the same output `model_id_duplicate` (`namespace` `acceptance`): `explain` and every export refuse them.

**Nodes.**
- Every node has `node` (what it is) and `reads`, the sorted ids of the nodes its value read. A leaf reads
  nothing, and a node read twice is listed once.
- Paths are relative to the model folder, with `/`.
- A node of the general logic (`max_single_income`, from the rules and the data only) has `general:` before
  its id and the member `general: true`.
- A node in the reference state, which the economy's steady state reads, has `reference:` before its id and the
  member `reference: true`; a cap with a reading points at its `reference`. Its regens and objectives are such nodes
  too: `reference:regen:<id>:<amount or every>` and `reference:objective:<id>:<value or horizon>`, whose `ref` is that
  member.
- An economy output (`price:<resource>`, `activity_value:<activity>`) reads `economy:steady`, which reads what the
  steady state's program was built from: its reference-state nodes, its data rows and its gates (`entry:<id>`). In
  this version an economy output's tree is the whole steady state's; a price's provenance file names it in `shared`
  (PRICE-4a2).

| `node` | Ids | Members |
|---|---|---|
| `threshold` | `threshold:<id>` | `id`, `form`, [`round`], `file` (`exports.json`), `ref`, `sha256` of its entry |
| `price`, `activity_value` | `price:<resource>`, `activity_value:<activity>` | `resource` or `activity` |
| `economy` | `economy:steady` | `solve` (`steady`), `file` (`model.json`) |
| `value` | `value:<id>` (#464 W1, a value's provenance file) | `id`, `file` (`exports.json`), `ref` (its entry), `sha256` of the entry; it reads the outputs and flow amounts it computes with and the prices it counts in |
| `valuation` | `valuation:<pool>` (#466 W3, a valuation's provenance file) | `pool_id`, `resource` (the binding's `valuation`), `file` (`bindings.json`), `ref` (its binding), `sha256` of the binding, `schedule` (`file` `schedule.json`, relative to the repository; `ref`, the pool's scale; `scale`, Q as read); it reads the price it weighs, when prices.json lists it |
| `price` (of prices.json) | `price:<resource>`, in a value's or a valuation's provenance file | `resource`, `file` (`out/prices.json`), `sha256` of that file's bytes, `class`, `status`, `price`, `milli` and `provenance` (the price's own file) as prices.json delivered them; it reads nothing |
| `rule` | `rule:<id>` (its value), `general_logic:<id>`, `offset:<id>` (`live.offset`); the flow amounts `flow:<id>:consumes:<resource>`, `flow:<id>:produces:<resource>` and `flow:<id>:moves`; `entry:<id>`, a rule consulted for its logic only (the cap of `max_single_income`, and an income whose amount needs the account state, which its store's storage cap bounds) | `kind`, `id`, `file`, `ref` (the pointer of the expression, or of a cap's `reading`, or a random rule's form; for `entry:` the rule's), `sha256` of the rule entry, and its `status` and `provenance` as written; a random rule whose value the run carries as its enclosure adds `exact_values`, `[{"unknowns", "value"}]`, the exact value per scenario |
| `unknown` | `member:<unknown>:<member>`; `point:<unknown>` (an interval or a distribution) | as a rule, with `member` for a member; `ref` is the unknown's |
| `row` | `row:<table>[<key parts joined with commas>]` | `table`, `key`, `file`, `ref`, `sha256` of the row, `status`, `provenance` (the row's, else the table's) |
| `reading` | `reading:<fact>` | `fact`, `value`, `observed_at_unix_ms`, `source` |
| `cleared` | `cleared:<id>` | `id`, `value` |
| `entity` | `entity:<class>[<id>].<attribute>` | `entity_class`, `entity`, `attribute`, `value` |
| `entities` | `entities:<class>` | `entity_class`, `entities` |

The last four come from the account state, so an output whose tree holds one is per-account.

### `acmodel explain <model> <output> --state <file>`

It runs the model as `run` does and prints the provenance document of `<output>` in `data.provenance`, beside
`path`, `model_id`, `state` and `output`. It writes nothing.
- For `price:<resource>` and `activity_value:<activity>` it also computes the economy's steady state, without the
  cache, with the keys under `lp` and `economy`; its `result` is the output as "The joint price vector" shows it.
- An id that is not an output of the model is `usage_invalid` (`output_unknown`): for an economy output, an id that
  names no resource (no activity) of the model, or none of the steady state (an activity it leaves out).
- A blocked output has no tree. The errors that block it are reported, with exit status 1 (for an economy output,
  those of the steady state, each needed by the output).

### `acmodel export thresholds <model> --state <file>`

It runs the model, then writes into the model folder:
1. `out/provenance/thresholds/<id>.json`: the provenance document of each threshold, as `explain` prints it;
2. `out/thresholds.json` (`acmodel.thresholds.v1`), last.

| Member of `thresholds.json` | Value |
|---|---|
| `schema_version` | `acmodel.thresholds.v1` |
| `model_id`, `versions` | as in a provenance document |
| `thresholds` | a list sorted by `id`. Each entry has `id`, `form`, `dimension` (the type of its number), `status` and `provenance` (the path of its provenance file). A `constant` adds `value`; a `fact_offset` adds `fact`, `comparison`, `reference_fact` and `offset`. `value` and `offset` are JSON integers. |

**Only account-independent values are exported** (#424, ruling 66). These files are delivered with the
resource repository. So a threshold is refused (`export_refused`, exit 5) when it is:
- `blocked`. The errors that block it are reported too.
- `per_account`: it read the account state. Such a value is never written into a shared output; `run` and
  `explain` show it locally.
- `provisional`: not confirmed, and not accepted (see "The export policy"). An accepted provisional threshold is
  written with its `status` `provisional`, and its provenance file records the acceptance.
- `not_integer` or `out_of_range`: its exact value is not an integer (`exports.json` can declare its `round`),
  or lies beyond ±(2<sup>53</sup> − 1). A confirmed threshold that read unknowns has a value or an
  enclosure per scenario, all within one value at export precision: one integer throughout is exported, and
  anything else is refused as `not_integer`, with a value that is not an integer, or an enclosure as
  `<low>..<high>`.
- `not_single`: an accepted provisional threshold whose scenarios are several integers (`<lowest>..<highest>`);
  none of them is picked.

**Writing.**
- When any threshold is refused, nothing is written.
- A write that fails is `export_write_failed`.
- The files have sorted keys, a two-space indent, UTF-8 and LF line ends.
- Nothing is deleted, not even the provenance file of a threshold that `exports.json` no longer lists.

### The export policy

What a delivered file takes from an output (#424 design 6.6; `src/acmodel/export/policy.py`):

| Output | Threshold | Table cell | Scoring placeholder |
|---|---|---|---|
| confirmed | its value | its value | its value |
| provisional | refused unless accepted | `null` (an unresolved estimate) unless accepted | refused unless accepted |
| blocked | refused | refused | refused |
| per-account (it read the account state) | refused | refused | refused |

- **Acceptances.** An entry of `acceptances` in exports.json accepts one provisional output (for example a value
  marked as provisional until a device check): it is delivered, and its provenance file records the acceptance.
- **Numbers of the tables and the scoring documents.** The output's exact value times the declared `scale`,
  rounded by the declared `round`: `floor`, `ceil` or `half_even` (to the nearest, a tie to the even integer).
  Every scenario of the output, each variant and both ends of an enclosure, must give the same integer, and then
  the true value gives it too (rounding never decreases). Otherwise the value is refused (`not_single`, with
  `<lowest>..<highest>`); an integer beyond ±(2<sup>53</sup> − 1) is `out_of_range`.
- **Booleans** must be one value in every scenario; an undecided one is `not_single` (`false..true`).
- **Provenance files.** Each output a file delivers has its provenance document, as `explain` prints it, in
  `out/provenance/<kind>/<id>.json` of the model folder: `rules/` for `rule:<id>`, `general_logic/` and
  `thresholds/`; `export prices` writes each price's in `prices/` (PRICE-4a), naming the steady state's tree, which it
  keeps under the state root, by its digest instead of holding it (PRICE-4a2; "A shared tree").

A refusal is `export_refused` at the threshold, cell or placeholder, with the errors that block a blocked
output; the export then writes nothing.

### `acmodel export tables <model> --state <file> --repo <repository>`

It writes the tables of exports.json into the working tree of the resource repository `--repo`, and the
Runtime's own validator checks each of them (#424 design 6.1, design-py 6.1; `src/acmodel/export/tables.py`).
1. **The validator.** `paths.actinglab` (`contracts/cli.md`) must name it; otherwise the export is
   `export_validator_missing` (`not_configured`, exit 5), and nothing is computed or written.
2. **The run.** The model is evaluated for the state as `run` does, without the cache. A table id given twice
   (`model_id_duplicate`, `namespace` `export_table`), a `valid_until` that names no window
   (`rule_reference_missing`, `expected` `window`), a cell that names no output (`expected` `output`) or an
   output of the wrong type for its column (`expr_dimension_mismatch`, `operator` `table`) refuse the export.
3. **The cells** follow the export policy. A refused cell refuses the whole export, and nothing is written.
4. **The files.**
   - `<repository>/tables/<table_id>.json`: `{schema_version: "actingcommand.table.v1", game, table_id,
     row_key, columns, rows}`. Each column keeps `name`, `type`, `min`, `max`, `allowed` and `nullable` as
     declared, and a `valid_until` becomes `valid_until_unix_s`, the end of its window. Each row is the list of
     its cells in the order of the columns.
   - The provenance file of each output a cell delivers (not of a `null`).

   A table is canonical JSON (JCS, `src/acmodel/export/jcs.py`): object keys sorted by their UTF-16 code units
   (not by code point: the two differ above U+FFFF), no whitespace, minimal escapes, UTF-8, no final newline;
   numbers only as integers within ±(2<sup>53</sup> − 1), never a float.
5. **Validation.** For each table written:
   `<paths.actinglab> --json resource validate --repo <repository> --changed-path tables/<table_id>.json`. It
   passes with exit 0 and the answer's entry for the file `valid`. A refusal is `export_table_invalid`, with
   the validator's `standard_pack_problem` in `problem` and its JSON pointer in the table as the error's `ref`.
   A validator that cannot be started, runs past `export.validator_timeout_ms` or answers otherwise is
   `export_validator_missing` (`start_failed`, `timeout`, `answer_invalid`).

   Both shapes `actinglab` prints are read, so `paths.actinglab` may name a Runtime's `actinglab` of 0.12.49 or
   earlier, or of 0.12.50 on (`src/acmodel/export/validator.py`). An answer with a top-level `outcome` and no `ok`
   is the CLI line (Workflow #434 LAB-2b, the Runtime's `contracts/lab-two-entries.md` §9.3): it passes with
   `outcome.category` `success` and the file's entry in its top-level `entries`, and refuses with a non-zero
   exit, `outcome.category` `error`, its `outcome.code` (`validator_code`), `message` and `details` (which may
   be absent; the problem and pointer are read from them as from the envelope's). Any other answer is the
   envelope: it passes with `ok` true and the entry in `data.entries`, and refuses with a non-zero exit, `ok`
   false and its `error` (`code`, `message`, `details`). The tool never passes `--via`, whose lines keep the
   envelope.

**One change.** When a write fails (`export_write_failed`) or a table is not accepted, every file the export
wrote gets its previous bytes back: a file that was not there is removed again, and so is a folder the export
created. The export never commits, and deletes nothing else, not even a table that exports.json no longer lists.

**`data`** holds `path`, `model_id`, `state`, `repo`, `tables` (each `table_id`, `file`, `nulled`: the cells
written as `null`, each `{row, column, output}`, and `accepted`: the outputs delivered under an acceptance) and
`written`, every file written.

### `acmodel export scoring <model> --state <file>`

It fills the scoring templates of exports.json (#424 design 6.2; `src/acmodel/export/scoring.py`).
- **A template** (`scoring.template.json`, say) is the resource side's: gates, terms, `on_unknown`, tie-breaks.
  Each number the model gives it is a placeholder, `{"$model": "<output id>", "scale": <integer ≥ 1>,
  "round": "floor" | "ceil" | "half_even"}`; nothing else of the template changes.
- **Reading.** A template is strict JSON ("Reading JSON"), and a placeholder holds exactly those members
  (`model_file_invalid`, `format` `scoring.template`). A scoring id given twice is `model_id_duplicate`
  (`namespace` `scoring`); a placeholder that names no output, or a boolean one, is `rule_reference_missing`
  (`expected` `output`) or `expr_dimension_mismatch` (`operator` `scoring`).
- **Filling.** Each placeholder becomes its output's number by the export policy. One refused placeholder
  (`export_refused` at the placeholder: blocked, per-account, provisional and not accepted, `not_single`,
  `out_of_range`) refuses the whole document: a scoring document is never partly filled.
- **Writing.** Where `scoring.json` lives and which validator family reads it are not decided yet (367-D1). Until
  they are, a template that fills is refused as `export_refused` (`validator_path_unknown`, `output`
  `scoring:<id>`), and nothing is written (exit 5).

### `acmodel export prices <model> --state <file>`

The prices of the economy's steady state, with their coverage, the impact of their estimates and their acceptances (#424
ACM-PRICE PRICE-4a; addendum 2.1 §3.1–§3.4 and §3.7; the design's §4.1, §4.2 and §4.6; `src/acmodel/export/prices.py`,
`src/acmodel/core/impact.py`). It runs the model as `run` does, without the cache, computes the steady state with the keys
under `lp` and `economy`, assesses the impact of its estimates (below), then:
1. keeps the steady state's tree, which every price reads whole, once under the state root (PRICE-4a2; "Provenance", "A
   shared tree": `<paths.state_root>/provenance/<model_id>/<sha256>.json`), unless an intact copy is there already. It
   never goes into the model folder: it is about a megabyte for the smallest real model and several for the larger ones,
   and a copy per pool would make a large model's price files hundreds of megabytes or more;
2. writes into the model folder `out/provenance/prices/<pool>.json`: the provenance document of each pool's price, with
   its own nodes (the price, which reads `economy:steady`) and, in `shared`, the steady state's tree named by its digest
   (with that tree's nodes, the document `explain price:<pool>` prints), and, for a price delivered under an acceptance,
   that acceptance (`acceptance`: `file`, `ref`, `sha256` of the entry and its `accept_provisional` or `accept_zero`);
3. writes `out/prices.json` (`acmodel.prices.v2`), last.

It needs exports.json's `prices` (the game's κ): without it, `model_file_invalid` (`member_missing` at `/prices`), and
nothing is computed or written. The pools are the coverage section's: each resource that is not a slot.

**What is exported** (§3.1), by the pool's class in the coverage section:

| Class | Its price |
|---|---|
| `covered`, confirmed | the joint vector's coordinate |
| `covered`, provisional (with estimates, or another provisional input) | the coordinate, under a current `accept_provisional` (below); otherwise `pending` |
| `verified_zero` | 0, under an `accept_zero`; a conditional zero (its declaration names `facts`) only when its `scope` is `game` |
| `structural_gap`, `unknown` | `pending` |

and `pending` whatever the acceptances when the coordinate is withheld (`withheld`, "The joint price vector") or the pool's
static component read a provisional derive that has no estimate (`estimate_missing`, below; a verified zero excepted).

**An acceptance of a price** (exports.json `acceptances`, `output` `price:<pool>`):
- `accept_provisional: {ref, until, binds, scope, flips}` (§3.4). `binds` is the sha256 of the canonical JSON (JCS,
  `export/jcs.py`) of the price's provenance file (without the acceptance the export records in it): `out/prices.json`
  shows it for each pool (`binds`). The file names the steady state's tree by its digest (`shared`, PRICE-4a2), so the
  model, a rule (an estimate too), a data row or the tool changing any node of that tree changes what every price binds,
  and the acceptance no longer holds: `acceptance_stale` (a warning, at its `binds`). `flips` lists
  the activities whose class flips in the impact assessment; it must hold every one that takes or brings in the pool,
  otherwise `acceptance_incomplete` (a warning, at its `flips`, `missing` those it lacks). `scope` is `"game"`, or a list
  of the aliases of the instances it was verified on: the same `schedule.json` pool is every instance's, and the Runtime
  has no value per instance, so only `game` delivers (`scope_partial` otherwise).
- `accept_zero: {ref, scope, until}` (§3.2), for a verified zero, with `scope` as above.

An acceptance names a pool of the model (`rule_reference_missing`, `expected` `output`, otherwise; a slot is none), once
(`model_id_duplicate`, `acceptance`). Only `export prices` applies it: `explain` and the other exports never do. One of a
confirmed price, or of the wrong kind for its class, changes nothing (the latter leaves it `not_accepted`).

**`estimate_missing`** (§3.4, §3.7). Each provisional derive the steady state read, through any node (the pending flows it
left out aside), belongs to the static components of the items that read it (a flow amount's activity, a regen's, cap's or
limit's subject, an objective's sink). One without an `estimate` cannot be assessed, so no acceptance can bind it: the
warning `estimate_missing` (at its `logic`, with the `pools` of its components), and each of those prices `pending`.

**The impact assessment** (§3.4, §3.7; `core/impact.py`). The Runtime's zero band holds rounding only (127 ii), so the
uncertainty of the estimates is assessed here.
- **Which estimates.** Each provisional derive with an `estimate` that the steady state read, in a component that is not a
  structural gap and holds no derive without an estimate. The others are listed as skipped (`structural_gap`,
  `estimate_missing`): every price of their components is pending whatever they are (the first version exports no part of
  a gap, §3.3).
- **Groups.** The estimates written with `of` that read a common unknown are one group and move together, by what their
  `of` reads in the reference state: the discrete unknowns it chooses, and the continuous ones (a random rule read as its
  enclosure among them) it computes with. Its passes: each point of its discrete unknowns, with each end (`low`, `high`)
  of each continuous one, every combination; in each, each estimate is its `of` there. An estimate written with `low` and
  `high` is a group of its own, with two passes: its lowest `low` and its highest `high`. A moved value is rounded as the
  derive rounds its value.
- **A pass** moves the group's derives, in every environment, to those values; every rule that reads one moves with it, and
  every other rule keeps its point value. A pass whose values are all the point values is the steady state's own vector
  (`by` `steady_state`). Any other pass is offered to the certificate first (below, #430 METHOD-C), which proves without
  solving that the pass's joint price vector is the steady state's (`by` `certified`). A pass it does not prove, and
  every pass when `impact.certify` is false (`cli.md`, "Configuration"), has its joint price vector computed again, as
  the steady state computes it, from the three solves to the selection, skipping what the vector does not read (the tie
  probes, the prices of the rules, the least losses, HiGHS's marginals, the forcing costs, and the range of an activity
  some optimum runs, which is never in K) (`by` `solved`). The tie probes (PASS-TIMING) decide `objective_tier_tie` and
  their `lp_probe_unverified`, warnings and gaps of the coverage section that a pass has neither of; they run after
  everything else of the three solves and change nothing another LP reads, so the vector is, coordinate by coordinate,
  what it was with them (`src/acmodel/core/flow.py`, `_Solver.tiers` and `_Solver.ties`). The steady state still runs
  them.
- **The certificate** (#430 METHOD-C, "D* invariance"). It reads what the steady state's own computation found, held in
  memory and never in its value, the cache or a file: S3's program and its exact optimum x*; S3's dual and the exact
  optimal point y* that the strong-duality check found; D*, in its complementary-slackness form with x* (`_restricted`);
  S3's optimal face, in its form with y* (`_optimal_face`); P, A, A* and V0; K, the coordinates of the max-min; and the
  joint vector with each activity's value at it. Where A has terms, S1 and S2 are read only through P, A and A*.
  1. **J.** The pass's program is built from the pass's graph and not solved: S3's program as the steady state builds it
     (`_program`). It is compared with the steady state's, row by row and column by column. The pass can be proven only
     when the two have the same columns with the same bounds, the same rows with the same senses and right sides, the
     same objective, and differ only in coefficients of activities' execution columns (one per activity and step), and
     there only in balance rows, overflow bounds and regen stops. J is the set of the columns whose coefficients differ;
     a J activity is an activity with a column in J. A pass whose program differs anywhere else (a cap's, a limit's or a
     regen's value, the members of a limit or an income cap, a move's bound, a goal sink's or a demand row's column, any
     bound or right side) is solved. A pass whose J is empty (no rule it moves reaches a coefficient of S3's program)
     takes no LP: C1, C2 and C3 have nothing to decide, and it is proven where C4 holds, whose comparison of P and A
     is made all the same (item 5; #430 C-2a-2a, the review of 11-28).
  2. **C1** (no optimum runs J). For each column j of J, the least of its dual slack s_j = (Aᵀy + w − c)_j over D*, with
     the steady state's coefficients, is above 0. A column that x* runs is tight on all of D* and fails at once, so does
     one whose slack at y* is 0; any other is an exact LP on D*. A least that HiGHS finds unbounded fails too, though D*
     allows none: every slack is at least 0 on it (#430 C-2a-2, 11-28). C1 reads the steady state alone, so each run of
     the assessment decides each column once, at the first pass that comes to it (a pass refused at an earlier column
     of its J decides no later one, item 9), which counts that LP in its `lps` (`certificate`, "Timing"); every later
     pass that has it in J reads that answer and counts none for it (#430 C-2a-2, 11-28). A run that resumes from a checkpoint ("Stopping and resuming") decides again the columns its own
     passes need (#430 C-3a): the answer is the same, the LP being exact, but which pass counts it depends on where the
     run resumed, in `timing_ms` alone.
  3. **C2** (no optimum runs J after the move). For each column j of J, the least of its dual slack over D*, with the
     pass's coefficients, is above 0: an exact LP on D* per column and pass.
  4. **C3** (K stays K). No J activity is in the steady state's K, and none would enter it with the pass's coefficients:
     its value on D* (what it produces less what it consumes, at the pools' coordinates) does not reach 0 from a finite
     least value below 0 and no higher. No LP is needed for an activity that moves out of or into a store (never in K),
     nor for one whose columns are all in J and lie in balance rows only, in the pass's program: its value is then
     minus the mean of its columns' dual slacks over the steps, which C2 keeps below 0 on all of D*. C2 decides the
     columns of J alone, so an activity with a column outside J takes no such way (#430 C-2a-2, 11-28). Otherwise the
     greatest of its value on D* is an exact LP, and its least one more when the greatest is 0.
  5. **C4** (no tier conflict). When A has no term, the steady state's and the pass's alike, it holds. The pass's A is
     read too (#430 C-2a-2a, the review of 11-28): a rule the pass moves may make an activity a protected acquisition,
     or give a protected one a term, where the steady state had none; S1 would then run what C1 shows no optimum of S3
     runs, and the pass solved would be `objective_tier_conflict` where the steady state is not. Otherwise P and A
     (term by term) must be the steady state's, no J activity is in P, and the walk below must hold; then A*' = A*
     and V*' = V0' = V0, so the pass has no `objective_tier_conflict`, and S1 and S2 are not solved. A pass whose
     walk fails is solved (re-solving S1, and S2 where A* moves, instead of the whole pass is a later slice, C-2b).
     - *The walk* (static: the program's structure only, every step at once). An entity in one of whose rows a column of
       a J activity differs is *short* where that activity brings in net less of it at the steady state's coefficients
       than at the pass's, *long* where more, and both where its net is the same and another of its rows differs (an
       overflow bound, a regen stop). Every taker of a short entity is stopped: an activity whose net amount on it is
       below 0 or that moves out of it, a goal sink of it, a demand row that costs it. A stopped activity makes short
       each entity it brings in more of than it takes, long each it takes more of than it brings in, and both each it
       brings in and takes alike; a stopped goal sink or demand row makes long each other entity it takes. This is
       repeated until nothing more is stopped. The walk holds when no activity of P and no demand row whose `main` is
       not 0 is stopped; no stopped activity is counted by an income cap (a J activity that is not stopped keeps what
       it earns there: item 1 leaves its income caps' rows as they were); and every short or long entity can hold more.
     - *An entity that can hold more*: one with no hard cap, storage cap, regen stop or read cap (its stock is free
       above, and its cyclic row only asks the cycle to end with at least its opening stock); one with a hard cap and no
       other (what overflows is income the cap blocks, and every step's income, every window's for a `void_at_reset`
       cap, may overflow); or one with a storage cap or a regen stop that nothing but its own regen brings in
       (production is lost at the cap, at most what the regen brings, and with no other income the stock never has to
       pass the cap). A short entity (or one that is both) must also have no regen that brings less than 0 in a step,
       since its takers are all stopped and its stock may then only rise. Any other entity fails the walk: a store or
       regen stop that an activity or a move fills too, a read cap, more than one cap. An income cap is none of these
       caps: what it counts is the walk's own condition above (no stopped activity is counted by one), and its row is
       as it was (#430 C-2a-2a, 11-28).
  6. **Why it is exact** (the original proposal's appendix B2). C1: every optimum of S3 has x_J = 0, so x* is feasible
     for the pass and V0' ≥ V0. C2: every point of D* is dual feasible for the pass at the cost V0, so V0' ≤ V0; so
     V0' = V0 and D* ⊆ D*'. A point of D*' that broke an old row of J would give, on its segment to a point of D* (all
     of it dual feasible but for J's rows, at the cost V0), a point of D* where a slack of J is 0, against C1: so
     D*' = D*. C2 is strict, so every optimum of the pass has x_J = 0, where the two programs are one: S3's optimal
     face, each `most` and each range on D* outside J are the steady state's. With C3, K, its functions and their ends
     are the same, so each step of the selection is the same LP on the same face, and the vector is the steady state's,
     coordinate by coordinate. C4: the steady state's optimum of S2 is an optimum of S3 (V* = V0), so it runs no J, is
     feasible for the pass and gives A*' ≥ A*. A solution of the pass with each stopped activity, its moves, each
     stopped sink and demand row set to 0, and each short or long entity's stock laid again (a hard cap's overflow, a
     store's or a regen stop's lost production taking what is no longer used, as late as the cap asks, from a start
     stock the cycle returns to: the stock at the cycle's end is a monotone and continuous function of the start, below
     the cap at the cap and at least the start where the start is the solution's own, or 0 for a short entity) is a
     solution of the steady state's program with the same A: so A*' ≤ A*. That optimum of S2 then gives
     V*' ≥ V0 = V0', and V*' ≤ V0' always.
  7. **A proven pass** (`by` `certified`). Each pool's coordinate is the steady state's, and each activity's value at the
     vector the steady state's, but a J activity's, which is computed at that vector with the pass's amounts (null for
     one that moves out of or into a store). Nothing is solved again.
  8. **Exact or not at all.** Every LP of the certificate is solved on D*'s complementary-slackness form and reads only
     a certified optimum or HiGHS's unbounded status ("Exactness and failures"). One that is not certified (the pivot
     cap included) or fails (`lp_solve_failed`, `lp_numeric_check_failed`) refuses the certificate: the pass is solved.
     Nothing warns, nothing blocks: the certificate never approximates and never refuses an export. Its LPs, and their
     second tries, are counted in the pass's `timing_ms` (`lps`, `certificate`; "Timing"), and warn of nothing. A
     blocked program of the pass is the pass's refusal (`impact_blocked`), as a blocked vector is.
  9. **What refused it** (#430, 11-12). With `impact.certify` true, each pass records `refused_by`: for a pass the
     certificate does not prove, the first condition that refused it, `program` (its program differs from the steady
     state's elsewhere than item 1 allows), `c1`, `c2`, `c3` or `c4` (that condition does not hold) or `lp_unverified`
     (an LP of the certificate is not certified or fails, item 8); null for a proven pass and for the steady state's
     own vector. The conditions are taken in that order, and each one's columns or activities in order (by activity,
     then step): the first that fails, or whose LP is not certified or fails, decides. With `impact.certify` false no
     pass has the member. So why a pass was solved reads from the export, without running the assessment again.
  10. **The probes.** A proven pass reads no probe of its own: its K, its `most` and its ranges are the steady state's,
      whose probes in an assessed component are all verified (an unverified `most`, `range` or tie makes its component
      a structural gap, whose estimates are skipped; a forcing cost alone, the one that does not, no price reads). So a
      proven pass is the steady state's vector. Solving the same pass computes its own probes on its own program, and
      one that the pivot cap leaves unverified drops its activity from K (`_Solver.joint`), so a solved vector may
      differ from the exact one. Where `verify passes` finds a proven pass whose solved vector differs, that solve's
      unverified probes are looked at first (`certificate_mismatch`, `unverified`).
  11. **A steady state from the cache.** The cache keeps none of what the certificate reads (`flow.encode`). An
      assessment whose steady state came from the cache computes it again once, at its start, before any pass, without
      the cache. The value computed again, as the cache keeps it, in canonical JSON, must be the cached one byte for
      byte; otherwise `steady_state_mismatch` (exit 6), and nothing is assessed or written. Then the assessment reads
      the one computed again: it never falls back to solving every pass, and nothing the certificate reads goes into
      the cache. `export prices` computes without the cache, so an export of today never takes this way. No node's
      value changes, so C-0 left the `economy` kind's evaluator version at 11; the D* LP retry (#430, 11-13) moved it
      to 12, as an LP on D* can now give what it refused before (`cache/keys.py`).
- **Timing** (PASS-TIMING; #430 METHOD-C; #430 C-2a, the LPs). Each pass records how long it took and what HiGHS ran
  for it, `timing_ms`, on a monotonic clock, in whole milliseconds rounded down: `{stages, lps, total}`, or null. How
  its vector was found is said by its `by` alone; `timing_ms` times and counts, and decides nothing. `stages`, only for
  `by` `solved` (null for `certified` and `steady_state`, which run no stage), holds every stage, 0 for one that did
  not run; each is the time from the end of the stage before it to its own end, so the stages never overlap:

  | Stage | What it times |
  |---|---|
  | `model` | the program built from the pass's graph (the call that solves it) |
  | `optimum` | S3, V alone, and its basis |
  | `acquisition` | S1, A alone (0 when A has no term) |
  | `value` | S2, V with A ≥ A* (0 when A has no term) |
  | `dual` | S3's dual, its exact check and optimal point, S3's optimal face and D* in their complementary-slackness form |
  | `projections` | each pool's projection per step: the re-solves at ±grain and the LPs on D* |
  | `intervals` | each pool's interval on D* |
  | `most` | the most an optimum of S3 runs each activity |
  | `ranges` | each activity's range on D* that K needs |
  | `selection` | steps 1 and 3 of the selection, and the withheld coordinates |
  | `max_min` | the lexicographic max-min over K |
  | `check` | the vector's exact check as a point of D*, and the activities' values at it |

  `lps` (#430 C-2a) holds, for each stage of the table and for `certificate` (the certificate's own LPs, "The
  certificate"), what HiGHS ran there, each an integer: `runs`, each time HiGHS solved an LP (an LP that S3's instance
  solves again at ±grain, PRICE-2d, is one; a second try is one more); `again_infeasible` and `again_other`, its second
  tries ("Exactness and failures", "Other failures": of an LP on D* it first found infeasible, and of one whose first
  status was none of optimal, infeasible and unbounded); `highs_ms`, the time of those runs; and `exact_ms`, the time
  spent making their answers exact and checking them (`core.exact` and the exact checks). Every pass has all of them,
  0 where nothing ran: a `steady_state` pass's are all 0, and a `certified` pass has the certificate's alone. The
  counts do not depend on the clock (where the time chooses the way, PRICE-2d, both ways are exact work, and neither
  runs HiGHS); the times do. So a pass that is slower shows whether it solved more LPs or each took longer, and
  whether HiGHS or the exact work took it.

  `total` is the whole pass, from its start to its vector: for `solved`, the moved rules computed again, the program
  built and every stage, so at least the sum of the stages; for `certified`, the moved rules computed again, the
  program built and compared, and the certificate's LPs; for `steady_state`, the comparison of its values with the
  point values. `timing_ms` is null where no time of the pass is there to give: a pass whose vector came from the
  cache, which keeps no timing (`by` `solved`: only a solve gives a vector node). A pass's graph computes without the
  cache, so an export writes none today. A pass that an assessment resuming from a checkpoint takes back (C-3a,
  "Stopping and resuming") is no such pass: it comes back with the `by`, `refused_by`, vector and `timing_ms` of the
  run that computed it, as they are, as `--reuse-assessment` takes a group over ("Taking an assessment over"), from
  its file in the checkpoint folder. The member `source` that PASS-TIMING wrote is gone, with no reading
  of it kept (#430, 11-12): `by` says what it said. The timing is in two places, each pass's `timing_ms` and the
  steady state's `steady_timing_ms` (below): no pass reads it, and neither a node's value (the vector's, the steady
  state's, so nor the cache), the price provenance files (so no `binds`), the shared tree, `estimates`, `counts` nor
  any other member of prices.json holds any of it. No node's value changes with it, so the `economy` kind's evaluator
  version stays 12 (#430 C-2a; `cache/keys.py`). Two exports of the same inputs by the same tool, libraries and
  configuration differ in it alone; with `impact.certify` set otherwise, in it, `by` and `refused_by` alone. An export
  that resumed from a checkpoint is one of them: its passes taken back keep the timing of the run that computed them,
  and each run counts C1's LPs on its own passes ("The certificate", item 2).
- **The steady state's timing** (#430 C-2a). `export prices` computes its steady state without the cache, on the same
  clock, and records it as a solved pass records its own: `steady_timing_ms`, `{stages, lps, total}`, or null. Its
  `stages` are the vector's twelve and the four the vector skips, in the order the steady state runs them:

  | Stage | What it times |
  |---|---|
  | `ties` | the tie probes, after `dual` (`objective_tier_tie`) |
  | `losses` | the least losses |
  | `rules` | the prices of the rules (their re-solves and HiGHS's marginals) and the activities' values per step, after `projections` |
  | `forcing` | the forcing costs, after `check` |

  so `model`, `optimum`, `acquisition`, `value`, `dual`, `ties`, `losses`, `projections`, `rules`, `intervals`,
  `most`, `ranges`, `selection`, `max_min`, `check`, `forcing`; its `projections` holds HiGHS's marginals and their
  cross-checks too, and its `ranges` every range the judgements read. `lps` holds the same members for each of them
  (no `certificate`). `total` is the steady state's node, from its start to its value. It is null only where the
  steady state the export reads holds no timing; an export computes it in the run, and one that came from the cache
  is computed again ("The certificate", item 11), so it always has one. An export that takes its assessment over, or
  resumes it from a checkpoint, records its own steady state's. `acmodel economy` shows none of it: its `data` and the
  run's outputs are the value, which the cache keeps and which holds no timing.
- **What it finds:** each pool's price range over the steady state and every pass (`impact`); and the activities whose
  class flips: the sign of their value at the vector (positive, zero, negative) is not the same in the steady state and in
  every pass. The Runtime's zero band, which needs the pools' scales and the rules' effects, is PRICE-4b's; an activity that
  moves out of or into a store has no value, and no class.
- **Refusals:** an estimate whose `of`, `low` or `high` is blocked, or a pass whose vector is blocked, is `export_refused`
  (`impact_blocked`, `output` the derive's `rule:<id>`, `value` the pass, at its estimate) with the errors that block it,
  each needed by it; one that needs the account state is the same, `per_account`. Nothing is written.

**`out/prices.json`** (`acmodel.prices.v2`):

| Member | Value |
|---|---|
| `schema_version` | `acmodel.prices.v2` |
| `model_id`, `versions` | as in a provenance document |
| `shared` | the tree the price documents share (PRICE-4a2), by its root's id (`economy:steady`): `sha256`, the digest each price's file names it by; `versions`, the model's versions it was computed from (what `verify prices` computes it again from); `nodes`, how many nodes it holds. The tree itself is under the state root only |
| `unit_milli` | κ, from exports.json |
| `prices` | one entry per pool, by id (below) |
| `slots` | the slot resources, by id: no pools, so not priced here |
| `estimates` | each provisional derive the steady state read, by id: `rule`, `value` (its point value), `estimate` (as written, or null), `components`, `assessed`, and `skipped` (null, `structural_gap` or `estimate_missing`) |
| `impact` | the assessment's groups, each `{rules, unknowns, passes, prices, flips}`: its derives; the unknowns they move by; each pass's `at` (each unknown's point or end, or the derive's `low` or `high`), `values` (each derive's moved value), `by` (#430 METHOD-C: how its vector was found, `solved`, `certified` or `steady_state`; "A pass", "The certificate"), `refused_by` (#430 METHOD-C, only with `impact.certify` true: the first condition of the certificate that refused the pass, `program`, `c1`, `c2`, `c3`, `c4` or `lp_unverified`, or null for a `certified` or `steady_state` pass; "The certificate") and `timing_ms` (PASS-TIMING; #430 C-2a; "Timing" above: null, or `stages`, each stage's milliseconds by name, or null, `lps`, each stage's and the certificate's LPs by name, `runs`, `again_infeasible`, `again_other`, `highs_ms` and `exact_ms`, and `total`, the pass's milliseconds; integers); the pools whose price moves in it, with `low` and `high`; and the activities whose class flips in it |
| `steady_timing_ms` | #430 C-2a: the steady state's `stages`, `lps` and `total`, as a solved pass's `timing_ms` but over its sixteen stages ("The steady state's timing"), or null; integers. Every file written from C-2a on has it; an earlier one does not |
| `counts` | the pools of each class, and how many are `exported` and `pending` |
| `evaluator` | the evaluator digest (#424 PRICE-REUSE; `cli.md`, "Cache", "The evaluator digest"): `sha256`, over the other three; `source`, the digest of the tool's source files; `libraries`, the versions of the libraries the steady state's node declares (`numpy`, `python`, `scipy`); `config`, every configuration key but those that never change a result and those only the plan reads (both listed, key by key, in `cli.md`), by its dotted name (`expr.max_bits`, `lp.grain`, `unknowns.seed`, …), sorted, with its value: an integer (its decimal text beyond ±(2<sup>53</sup> − 1)), a string or a boolean. Every file written from PRICE-REUSE on has it; an earlier one may not. It is in neither `versions` nor a price's provenance file |
| `reused_assessment` | only in a file whose assessment was taken over (`--reuse-assessment`, below): `prices_sha256`, the sha256 of the earlier prices.json's bytes; its `versions`; `shared`, each of its shared trees' digest by root; `evaluator`, its evaluator digest's `sha256`; `members`, what was taken over (`estimates.assessed`, `estimates.skipped`, `impact`, `prices.flips`, `prices.impact`) |

A pool's entry: `pool`; `class`, `status`, `reasons` and `component`, from the coverage section; `price`, the exported price
as an exact rational, or `pending`; `milli`, the price times κ (thousandths of a priority per unit), or null; `pending`,
each reason that holds, in this order: `structural_gap`, `unknown`, `withheld`, `estimate_missing`, `not_accepted`,
`acceptance_stale`, `acceptance_incomplete`, `scope_partial` (empty when exported); `joint`, its entry of the joint vector
(`value`, `interval`, `by`, `withheld`), shown for analysis whatever is exported; `degenerate`, whether its interval on D* has
two ends; `varies_by_step`, whether its price differs between the steps of the cycle; `impact`, its price range over the
assessment (`low`, `high`), or null when no estimate of its component was assessed; `flips`, the activities that take or
bring it in and whose class flips; `binds`; `acceptance`, its entry of exports.json (with `entry`, its pointer), or null;
and `provenance`, its provenance file. The provisional derives its component read are the top-level `estimates` whose
`components` hold its `component`.

`acmodel.prices.v1`, which `export prices` wrote before, is the same but for one member: each pool's entry also lists
`estimates`, the provisional derives its component read (the same list for every pool of a component), and it has
none of `evaluator`, `reused_assessment` and `steady_timing_ms`. A v1 file is still read, by that version's format, and
verified: `verify prices` checks it as it checks a v2 file, and `bindings check` reads its coverage from either.
`export prices` writes v2 only. The two members PRICE-REUSE added, and `steady_timing_ms` (#430 C-2a), are optional
members of v2, with no new `schema_version`: a v2 file written before them is still a v2 file, read as before.

**Taking an assessment over** (`--reuse-assessment <folder>`, #424 PRICE-REUSE). The impact assessment is the bulk of an
export's time, and it reads neither exports.json (the acceptances are applied after it) nor the account state; so an
export whose model, tool and configuration are those of an earlier one may take its assessment over instead of computing
it again, and pays one steady state. The earlier export is named by its out folder, never looked for; its `prices.json`
is read first (`model_file_invalid` when there is none, or it is no prices file).
1. Its `versions` (`rules`, `data`, `tool`) and its `evaluator` must be this export's, member by member, after the model
   is run and before the steady state is computed. A file without `evaluator` (written before PRICE-REUSE, or a v1 file)
   is never reused (`not_recorded`).
2. The steady state is computed, and its tree; each shared tree's digest must be the recorded one.
3. Then, without the assessment, each pool's `flips` and `impact`, each estimate's `assessed` and `skipped`, and the
   groups (`impact`) are the earlier file's (checked as `export prices` writes them, `model_file_invalid` otherwise, and
   for the same pools and estimates); everything else is computed as without the option: the coverage, the joint vector,
   the provenance files and `binds`, the acceptances of exports.json with what they lack (`acceptance_incomplete` reads the
   flips taken over), the counts. prices.json records `reused_assessment`; without that member it is, byte for byte, the
   file the full export writes from the same inputs, but for each pass's `by`, `refused_by` and `timing_ms` and for
   `steady_timing_ms`, and the provenance files are the full export's. The groups are taken over with their passes'
   `by`, `refused_by` and `timing_ms` as they are (PASS-TIMING; #430 METHOD-C): they record the earlier run, which
   computed them with `impact.certify` as it was then (no key of the evaluator digest, `cli.md`), and this one timed
   none; its `steady_timing_ms` is its own steady state's, and the earlier file's is neither read nor taken over. Each
   pass taken over has a `by` of the three and a `timing_ms` of the shape above (with its `lps`); either every pass of
   the file has a `refused_by` or none has, and where it has, it is one of the six conditions when its `by` is
   `solved` and null otherwise ("The certificate"). Otherwise `model_file_invalid` at the pass: a file written before
   C-2a (`timing_ms` with `source` or without `lps`, or a pass without `by`) is never taken over, and its evaluator
   digest's `source` is not this tool's anyway.

Anything that differs is `reuse_refused` (exit 5; one error per member, `member` such as `versions.rules`,
`evaluator.config.lp.grain` or `shared.economy:steady`, `expected` the earlier value and `found` this export's, `none` for
a side without it, `ref` its pointer in the earlier file), and nothing is assessed or written: the export never falls
back to the full one. The folder is only read; it may be the model's own `out`, which the export then writes over.

**Refusals and writing.** A blocked steady state is `export_refused` (`blocked`, `output` `economy:steady`, at `/prices`)
with the errors that block it; so are the assessment's (above). Then nothing is written. The warnings `estimate_missing`,
`acceptance_stale` and `acceptance_incomplete` never change the exit status. The files have sorted keys, a two-space indent,
UTF-8 and LF line ends; a write that fails is `export_write_failed` (the shared tree is written first, so a failure there
writes nothing into the model folder); with `--checkpoint`, the checkpoint folder, which is not in the model folder, is
written as the passes end, and the shared tree and the model folder only once the assessment is whole ("Stopping and
resuming"); nothing is deleted. `data` holds `path`, `model_id`, `state`, `unit_milli`,
`counts`, `shared` (by root, `sha256` and the state root's `file`) and `written` (the shared tree's file only when it was
written now), and with `--reuse-assessment` `reused_assessment`: the earlier prices.json's `file` and what this one
records of it; with `--checkpoint`, `checkpoint`: `folder`, `passes` (how many the assessment has), and `taken_back` and
`computed` (how many of them this run took back and computed).

**What it costs.** One steady state, then, for each pass that moves something, the certificate or one vector. The
certificate builds the pass's program without solving it and solves LPs on D* only: C1 once per column of J per run of
the assessment, C2 once per column of J per pass, and C3 at most two per J activity that needs them. A proven pass pays
that alone. A pass it does not prove pays it and then its vector, which solves as much of the steady state as the
vector needs, so a model whose open components read many estimates that the certificate does not prove pays roughly
that many times. An export that takes its assessment over pays the steady state alone; an assessment whose steady state
came from the cache pays it twice ("The certificate"); a run that resumes from a checkpoint pays its own steady state
again, then the passes it does not take back ("Stopping and resuming"). What each pass paid is its `timing_ms`, and the
steady state its `steady_timing_ms`: each stage's time, and the LPs HiGHS ran there and how long they took (#430 C-2a);
how a pass's vector was found, its `by`.

**Stopping and resuming** (#430 METHOD-C C-3a; `--checkpoint <folder>`). An assessment of many passes may take longer
than the host runs between two planned restarts, and an export that does not finish keeps nothing of its passes. With
`--checkpoint`, the assessment keeps each pass in a checkpoint folder as the pass ends, stops at a checkpoint between two
passes when it is asked to or the host gate holds, and a later run of the same command takes back the passes that an
earlier run of the same assessment finished and computes only the others. Without the option nothing of this is done:
no checkpoint is checked, the host layer is not called, and an export that stops has computed its passes for nothing.
1. **The folder** is the one the option names, never looked for, and made when it is not there; its place is under the
   state root (`paths.state_root`), never in a repository or the model folder, whose `out/` is delivered. It is checked
   as every folder a command writes into (`cli.md`, "Never in a Runtime install root"). The option is never given with
   `--reuse-assessment`, which computes no pass (`usage_invalid`, `argument_unexpected`, `argument` `--checkpoint`).
   The folder holds:
   - `checkpoint.json` (`acmodel.checkpoint.v1`), the assessment's identity (item 2), written once, by the run that
     starts the checkpoint, when its steady state and tree are computed and before its first pass;
   - `passes/<sha256>.json` (`acmodel.checkpoint.pass.v1`), one file per pass (item 3), written as the pass ends and
     named by the sha256 of the canonical JSON of `[<its group's derives, sorted>, <its name>]`, its name as
     `export prices` names a pass (`export_refused`, `value`; "`acmodel verify passes`", the passes named);
   - `STOP`, which a person puts there to stop the assessment at its next checkpoint (item 5).

   Each file is written as a temporary file beside it (`<file>.<random>.tmp`), then renamed over its name, with the
   bytes of the export's files (sorted keys, a two-space indent, UTF-8, LF); one that cannot be written is
   `export_write_failed`, and the files written before it stay. A temporary file that a stopped or killed run left is
   skipped, and never removed. The tool deletes nothing in the folder, `STOP` included.
2. **The identity** (`checkpoint.json`) is what makes a pass of one run the same pass of another, member by member:
   `model_id`; `versions` (`rules`, `data`, `tool`); `evaluator`, the evaluator digest as prices.json records it
   (`cli.md`, "The evaluator digest": the tool's source files, its libraries and every configuration key that may
   change a result); `certify`, the value of `impact.certify`, which the digest leaves out but which decides each
   pass's `by` and `refused_by`; `shared`, each shared tree's digest by root; and `steady`, the sha256 of the steady
   state's value as the cache keeps it, in canonical JSON (`flow.encode`; "The certificate", item 11), which never
   depends on Python's string-hash randomisation. `model_id`, `versions`, `evaluator` and `certify` are compared after
   the model is run and before the steady state is computed, `shared` and `steady` once the steady state and its tree
   are, before any pass. Each member that differs is one `checkpoint_refused` (exit 5; `member` as `reuse_refused`
   names it, such as `versions.rules`, `evaluator.config.lp.grain` or `shared.economy:steady`, or `model_id`,
   `certify` or `steady`; `expected` the checkpoint's value and `found` this run's; `ref` its pointer in
   `checkpoint.json`), and nothing is computed further or written; the files of `passes/` are then not read, so these
   are the run's only errors of the checkpoint. A `checkpoint.json` that cannot be read as `acmodel.checkpoint.v1`
   (strictly, as an input file is read: "Reading JSON") is `model_file_invalid` (`format` `acmodel.checkpoint.v1`, at
   the file), and nothing is compared, computed or written. A checkpoint is never partly taken back: another
   assessment, or the same one after any change of the model, the tool (an edit of a source file, even of a comment,
   or another checkout) or a configuration key of the digest, needs another folder. A folder without `checkpoint.json`
   starts a checkpoint: the run writes it and computes every pass.
3. **A pass's file** holds `schema_version`; `identity`, the sha256 of the bytes of `checkpoint.json`; `rules`, its
   group's derives, sorted; `pass`, its name; `entry`, the pass as prices.json lists it among its group's `passes`
   (`at`, `values`, `by`, `refused_by` with `impact.certify` true, and `timing_ms`), as the run that computed it wrote
   it; and `vector`, which prices.json does not hold and from which the group's ranges and flips are found: `prices`,
   each pool's coordinate, and `activities`, each activity's value at the vector (null for one that moves out of or
   into a store), by id, each an exact rational as its text.
4. **Taking passes back.** Once the identity is checked, or written, the assessment lists its passes in the order
   prices.json lists them (its groups, and each group's passes), and, before any pass is computed, reads the file of
   each pass that has one, strictly, as an input file is read ("Reading JSON"). Each must be its pass's file in this
   checkpoint: its `identity` is this `checkpoint.json`'s; its `rules`, `pass`, `entry.at` and `entry.values` are this
   run's for the pass; its `entry` has the shape of a pass taken over ("Taking an assessment over", step 3), with a
   `refused_by` exactly when `certify` is true; and its `vector` holds exactly the joint vector's pools and
   activities. Otherwise it is `model_file_invalid` (`format` `acmodel.checkpoint.pass.v1`, at the file, `ref` the
   member), and nothing is computed or written: a file is never passed over, nor its pass computed again in its place.
   A file of `passes/` that is no pass of the assessment and no temporary file is `checkpoint_refused` (`member`
   `passes`, `expected` its name, `found` `none`). Each problem is one error: first each such file's
   `checkpoint_refused`, by name, then each pass file's `model_file_invalid`, in the order of the passes, so the exit
   status (that of the first error) does not depend on how the folder lists its files. Then each pass that has a file is taken
   back as the run that computed it recorded it: its `entry` goes into prices.json as it is (its `by`, `refused_by` and
   `timing_ms` too; "Timing"), and its `vector` into the ranges and flips of its group and of the assessment, as a
   pass computed now would. Every other pass is computed, in that order, and its file written as it ends.
5. **The host, and stopping.** With the option, the export first takes the host caps of its process, as `watch` takes
   them (`cli.md`, "Host caps": below-normal priority and the Job), so on another platform than Windows it is
   `host_priority_not_applied` (`platform_unsupported`, exit 4). Before its steady state, and after `model_id`,
   `versions`, `evaluator` and `certify` are compared where the folder has a `checkpoint.json`, it checks the host gate
   as a batch starts (`cli.md`, "The gate"): the available memory below `host.memory.start_min_mib`, the committed
   memory above `host.memory.committed_start_max_mib` where it is set, a quiet window, the pause file. One that holds
   ends it with exit 4, each reason one `host_gate_paused`, and the steady state is not computed. It looks for `STOP`
   there too (as at a checkpoint, below): when it is in the folder, the run ends with exit 4 before its steady state,
   `assessment_stopped` (`reason` `stop_file`; `done`, how many pass files `passes/` holds, not yet read; `total` left
   out, as the passes are listed only once the steady state is computed) and then each `host_gate_paused` that holds,
   so a `STOP` left in the folder costs no steady state. A checkpoint is then
   the point before each pass that the run computes; nothing stops a pass that has begun. There the run stops when
   `STOP` is in the folder (only whether it is there is looked at: a look that fails other than by its absence is
   `host_reading_failed`, `stop_file`), or when the gate holds as at a checkpoint inside a batch: the available memory
   below `host.memory.pause_below_mib`, the committed memory above `host.memory.committed_pause_above_mib` where it is
   set, a quiet window, the pause file. The CPU load is left out, here and at the start: the priority and the Job's CPU
   cap already make the work give way, and a stop waits for a person to run the command again. When one holds, no pass
   is started, and the run ends with exit 4: `assessment_stopped` (`folder`; `done`, how many of the assessment's
   passes the folder holds; `total`, how many it has; `reason`, `stop_file` when `STOP` is there, `gate` otherwise),
   then each `host_gate_paused` that holds. Every pass computed is in the folder; nothing is written into the model
   folder, and no shared tree. A quiet window (`host.quiet_windows`; `cli.md`, "Quiet windows") is how a run is told to
   stop before a planned restart: it stops at its first checkpoint inside the window, so the window begins at least a
   pass's length before the restart. A run that is killed (the restart, Ctrl+C) loses the pass it was computing, and
   no other.
6. **What it writes.** prices.json records nothing of a checkpoint. Once every pass is taken back or computed, it is,
   but for each pass's `timing_ms` and for `steady_timing_ms` (this run's own steady state's), byte for byte the file
   an export without the option writes from the same inputs, tool and configuration; its provenance files and shared
   tree are that export's; and each pass taken back is its file's `entry`, `timing_ms` too. So it may be taken over as
   any export's (`--reuse-assessment`). The envelope's `data` adds `checkpoint` ("Refusals and writing"), and each
   pass written is one line of human text on stderr. A refusal or a failure (a blocked pass, a write that fails) ends
   the run as it ends one without the option, and the files of the passes computed before it stay in the folder.
7. **What it costs.** A run that resumes pays its own steady state again, then the passes it does not take back, and
   decides C1 again for the columns those passes need ("The certificate", item 2); one whose folder holds every pass
   pays its steady state alone.

### `acmodel verify prices <model> --state <file>`

The shared tree is not in the repository (PRICE-4a2), so this command computes it again and checks it against what
`out/prices.json` records (`src/acmodel/export/prices.py`, `verify_prices`). It runs the model as `run` does, without the
cache, then:
1. reads `out/prices.json`, of `acmodel.prices.v2` or `acmodel.prices.v1` (its reader checks it by its own version:
   `model_file_invalid`, `format` that version, or `acmodel.prices.v2` before the version is known, also when there is no
   such file; any other version is `value_invalid` at `/schema_version`, `expected` both; a file of another model is
   `value_invalid` at `/model_id`, `format` its own version);
2. for each tree it records (`shared`), compares the recorded `versions` with the model's: a tree computed from other
   versions cannot be computed again from this model, `shared_tree_stale` (at `/shared/<root>/versions`, with the
   `members` that differ), and then nothing is computed;
3. computes the steady state with the keys under `lp` and `economy`, as the export does (a blocked one reports the errors
   that block it, each needed by `economy:steady`), and its tree; its digest must be the recorded one, else
   `shared_tree_mismatch` (`recomputed`, `expected` the recorded digest, `found` the computed one): the tool, the account
   state or those keys describe the tree otherwise than at the export;
4. reads each price's provenance file that prices.json lists: each must name the recorded digest in `shared`, else
   `shared_tree_mismatch` (`referenced`, at that file's `/shared/<root>`);
5. when everything checks, keeps the tree under the state root unless an intact copy is there (`restored`).

Every problem is reported at once (exit 6); nothing but the state root's copy is ever written. `data` holds `path`,
`model_id`, `state`, `file` (prices.json) and `shared`, by root: `sha256`, `recomputed`, `nodes`, `file` (the state root's
copy) and `restored`. It costs one steady state, without the impact assessment.

### `acmodel verify passes <model> --state <file> --pass <name> …` (#430 METHOD-C)

The spot check of the certificate: a change of the model or of the tool may change which passes it proves, and this
command checks chosen passes both ways without an export. It runs the model as `export prices` does, without the cache,
computes the steady state with the keys under `lp` and `economy`, and the estimates the impact assessment assesses with
their groups and passes ("The impact assessment"). Then, for each pass named, in the order named:
1. the certificate ("The certificate"), whatever `impact.certify` says: whether it proves the pass, and else the first
   condition that refuses it;
2. the pass's vector solved, as a pass with `impact.certify` false computes it, with the activities whose `most` or
   range that solve could not verify (so left out of its K);
3. for a proven pass, the two vectors compared exactly: each pool's coordinate and each activity's value at the vector.

A pass whose values are all the point values is checked too: its J is empty, and its solve computes the steady state's
own vector again.

**The passes named**, one way of the two, never both:
- `--pass <name>`, given once per pass, in that order;
- `--passes-file <file>`: UTF-8 text without a BOM, one name per line, in that order. A line ends at LF, a CR just
  before it being part of the line end (CRLF); one line end at the end of the file ends its last line. Nothing else is
  taken off a line.

A name is as `export prices` names a pass (`export_refused`, `value`): each `<id>=<point>` of its `at`, sorted by id,
joined by `,` (`pt.a.b=low`; `unk.c=v1,unk.d=high`). Ids, points and ends hold neither `,` nor `=`. The name says its
group too: a `low` and `high` group by its derive, an `of` group by the unknowns it moves, which no other group moves.
Before the model is run, each of these is one error, and then nothing is run; they are found together and reported at
once, in the order given, but where both ways are given or neither, that one error is reported alone, as it leaves no
way to read the names (#430 C-2a-2, 11-28):
- both ways given, `usage_invalid` (`argument_unexpected`, `argument` `--passes-file`); neither, `usage_invalid`
  (`argument_missing`, `argument` `--pass`);
- a file that cannot be read, begins with a BOM or is not UTF-8, `model_file_invalid` (`unreadable`, `bom_present`,
  `utf8_invalid`; `format` `pass_list`, the empty pointer);
- an empty name (an empty `--pass`; an empty line of the file, or an empty file), `usage_invalid` (`pass_empty`,
  `argument` the option); a name given again, each time after its first, `usage_invalid` (`argument_unexpected`,
  `argument` the name).

After the steady state and before any pass is computed, each name that is no pass of the assessment (a skipped estimate
has none) is `usage_invalid` (`pass_unknown`, `argument` the name), and no pass is computed.

`data.passes` holds one entry per pass named, in that order: `pass`, its name; `rules`, its group's derives; `by`, what
an export with `impact.certify` true records for it; `certified`, whether the certificate proves it; `refused`, null, or
`{condition, columns, activities}`: the first condition that refused it, as an export records it in `refused_by`
(`program`, `c1`, `c2`, `c3`, `c4`, `lp_unverified`; "The certificate"), and what it names, in the two lists, one of
them empty (#430 C-2a-2, 11-28): for `c1` and `c2`, the column that fails; for `c3`, the activity that fails; for
`lp_unverified`, the column of the C1 or C2 LP, or the activity of the C3 LP, that is not certified or fails; for `c4`,
every J activity; for `program`, the column at which the two programs first differ (a column only one of them has or
whose bounds differ, a coefficient of it in a row, or its coefficient in the objective; the columns are compared first,
then the rows, then the objective), or none when they first differ at a row (one that only one of them has, or its
sense, right side or group). A column is named by its token, the parts of its key joined by `:` (an activity's
execution column is `x:<activity>:<step>`, its steps counted from 0);
`matches`, null for a pass not proven, else whether the two vectors agree; `differs`, `{pools, activities}`, each id
whose value differs with both values (`certified`, `solved`), both empty when they agree; `unverified`, the activities
the solve left out of K for a probe it could not verify; `timing_ms`, `{certificate, solve}`, the milliseconds each side
took.

A proven pass whose two vectors differ is `certificate_mismatch` (exit 6), one error per pass, once every pass named is
computed: the proof makes the proven vector the exact one, so a difference is a defect, or that solve's unverified probe
(look there first: "The certificate", the probes). `data` is given with these errors as without them (a failed command's
`data` is `{}` otherwise; `cli.md`, "Envelope"), so each pass's entry shows how its two vectors differ (#430 C-2a-2,
11-28). A pass the certificate does not prove is reported, and no error. A blocked steady state or pass is refused as
`export prices` refuses it (`export_refused`, exit 5). Nothing is written: no `out/`, no provenance file or shared tree,
no cache entry.

### `acmodel export values <model> --state <file>`

What one run of a rule of the schedule is worth (#464 W1; `src/acmodel/export/values.py`): the model's writer of the
schedule's fixed values. It runs the model as `run` does, without the cache, and computes the derivation graph only: no
steady state, no LP. The prices are those `export prices` delivered, read back from `out/prices.json`.
1. **The values.** exports.json's `values` ("`exports.json`", "A value"); without the member, `model_file_invalid`
   (`member_missing` at `/values`), and nothing is computed or written.
2. **The prices.** `out/prices.json` of the model folder, read by its reader (`model_file_invalid` without it; a file of
   another model is `value_invalid` at `/model_id`). Its `versions` must be the model's, and its `unit_milli` exports.json's
   `prices.unit_milli`: otherwise `export_refused` (`prices_stale`, exit 5; `output` `values`, one error per member that
   differs, `value` the member, `rules`, `data`, `tool` or `unit_milli`, `ref` `/versions/<member>` or `/unit_milli`). It is
   an error here, not the warning `bindings check` gives for its coverage: a value is counted in these prices, so they
   must be the model's. Export the prices again first. `tool` is acmodel's own version, which counts too: after an
   upgrade of the tool every prices.json is stale, so `export prices` (a heavy computation) runs again before `export
   values`, or `bindings check` of a repository with a value binding, can pass.
3. **The references** of every value are checked as the run checks its own (exports.json `values`, "A value"): one error
   per problem, exit 1, and nothing is written.
4. **Each value** is computed. A term counts per run: `times` × the days of `runs.per` / (the days of `per` ×
   `runs.count`), or `times` itself when `per` is `run`; a period's days are the model's own, as the economy reads them (a
   day 1, a week 7, a `days` period its `length`, a month 146097/4800, "The economy", Time). A resource's term brings in
   `amount` × that (out when negative); an activity's term brings in and takes out what one execution of each of its active
   flows produces, consumes and moves into or out of a resource, × that (a move into or out of a store is no pool's).
   Over the pools, what one run brings in less what it takes out (but out of a pool of `cost_paid_by_pool`), times the
   pool's `milli` in prices.json (the price × κ), but for the pools of `exclude`; rounded by `round`. Everything is exact.
5. **A quantity** (`rule:<id>`) is taken as the export policy takes an output ("The export policy"), and a flow's amount
   (a node of the graph, no output) the same way:
   - **blocked**: the value is `pending` (`blocked`);
   - **it read the account state** (`per_account`, as for a threshold: "Only account-independent values are exported"):
     refused (`export_refused`, `per_account`, `output` `value:<id>`, at the quantity, or at the term's activity);
   - **provisional**: delivered only under an acceptance of exports.json of that output (`acceptances`, `rule:<id>`),
     which the value then lists; otherwise `pending` (`provisional`). A flow's amount is no output, so a provisional one
     is always `pending`: give the rate a derive, accept it, and write the term by its resource;
   - **not one number** (variants of several values, or an enclosure): `pending` (`not_single`).
6. **A price** a value counts (one whose pool it brings in or takes out of, but out of a pool of `cost_paid_by_pool`, and
   of no pool of `exclude`) is the pool's exported price. One that prices.json does not export is `pending`:
   `price_pending`, with its `pending` reasons, or `price_missing` when prices.json lists no such pool (a slot, or a
   resource the coverage does not price). A price delivered under an acceptance (provisional, or a verified zero) adds
   that acceptance, `price:<pool>`, with its `ref` and `until`, but only while exports.json still holds it as prices.json
   recorded it: the price's `acceptance` there, without its `entry`, must be exports.json's acceptance of `price:<pool>`
   now, member for member (`note` included). exports.json is no part of `versions`, so a withdrawn or edited acceptance
   leaves prices.json current; the value is then `pending`: `price_acceptance_withdrawn` (exports.json accepts that price
   no more) or `price_acceptance_changed` (it holds another acceptance of it), with the pool. Export the prices again.
7. **Refusals**, each writing nothing (exit 5): a quantity of the account state (`per_account`); a value that rounds below
   1 (`value_not_positive`, with the rounded `milli` and the `exact` value: a value of 0 is no value, and a claim worth
   nothing at the prices is a placeholder written by hand); one beyond ±(2<sup>53</sup> − 1) (`export_refused`,
   `out_of_range`).

**Every value is listed, none refuses the others for being pending** (as prices.json lists every pool): a value that
cannot be exported is written `pending` with each reason, so the file is the list of what each value still waits for.

It writes into the model folder `out/provenance/values/<id>.json` for each value, a pending one too (`acmodel.provenance.v1`,
"Provenance": `output` `value:<id>`; `versions`, the model's now; `nodes`, the value's node, the trees of the outputs and
flow amounts it read, and a node per price whose entry of prices.json it read, as prices.json has it, a pending price
too; `result`, its entry below without `provenance`, so a pending value's says `pending` and each reason; and
`acceptances`, when it rests on any). A pending value's file holds what it could read: the quantities it computed before
one was pending, and the prices it read once every quantity was there. So a value that becomes pending has its file
written again, of the current versions, and no file of an earlier export stays behind with other versions or a number
that no longer holds. Then `out/values.json` (`acmodel.values.v1`), last:

| Member | Value |
|---|---|
| `schema_version` | `acmodel.values.v1` |
| `model_id`, `versions` | as in a provenance document |
| `prices` | the prices it counted in: `file` (`out/prices.json`), `sha256` of its bytes, and its `versions` |
| `exports` | `file` (`exports.json`) and the `sha256` of its bytes: the values are defined there, and exports.json is no part of `versions` |
| `unit_milli` | κ, as prices.json has it |
| `values` | one entry per value, by id (below) |
| `counts` | how many are `confirmed`, `provisional`, `pending`, and `partial` |

A value's entry: `id`; `status`, `confirmed`, `provisional` (it rests on an acceptance, of a quantity or of a price) or
`pending`; `fixed_value_milli`, the rounded value (an integer, what a binding writes), or null; `exact_milli`, the exact
value before rounding, or null; `round`; `acceptances`, each `{output, ref, until}` it rests on, sorted by `output`;
`pending`, each reason it waits for, `{reason, item}` (`blocked`, `provisional` or `not_single`, with the output or the
flow amount's node id, and `value` for an enclosure's ends; `price_pending`, with the pool and its `pending`;
`price_missing`, `price_acceptance_withdrawn` or `price_acceptance_changed`, with the pool: step 6), empty unless
pending; `partial`, whether it has `exclude`; `exclude` and
`cost_paid_by_pool`, as defined; `runs`, as defined; `yields`, what one run brings in and takes out of each pool, by pool
id (`pool`, `in` and `out` as exact amounts in the pool's own unit, `expected` when a quantity it rests on is an expected
value: it read a random rule or a derive with an `estimate`; `paid_by_pool`, `excluded`), or null when a quantity is
pending; and `provenance`, its provenance file (a pending value has one too).

Where its status shows in the schedule: nowhere. A bound value is written with `fixed_value_origin: "model"` whether
it is confirmed or provisional; how reliable it is, and what each acceptance waits for, is in this file and in `bindings
check`. The files have sorted keys, a two-space indent, UTF-8 and LF line ends; a write that fails is
`export_write_failed`. Nothing is deleted: the provenance file of a value that exports.json no longer lists stays as an
earlier export wrote it (a value that became pending has its file written again, above).

### `acmodel export valuations <model> --state <file>`

The base weight W of each pool valuation a valuation binding of `bindings.json` ties to the model (#466 W3;
`src/acmodel/export/valuations.py`). It runs the model as `run` does, without the cache, computes no steady state, and
reads the prices `export prices` delivered and the repository's `schedule.json` (two folders above the model folder).
Its result has its own file and its own format, `out/valuations.json` (`acmodel.valuations.v1`): `out/values.json` is
never touched, and a resource repository that reads `acmodel.values.v1` reads on as before.
1. **The valuations** are the valuation bindings of `bindings.json` ("`bindings.json`"), each one pool. A pool named by two
   is `model_id_duplicate` (`namespace` `literal`), and a `valuation` that names no resource of the model
   `rule_reference_missing` (`expected` `resource`, at the binding's `valuation`): exit 1, and nothing is written.
2. **The prices** are read as for `export values` (step 2 there): `out/prices.json` of the model's versions and of
   exports.json's κ, or `export_refused` (`prices_stale`, `output` `valuations`, exit 5).
3. **The pool** must be a pool of `schedule.json` that is no slot, whose `valuation` is a block with an integer
   `base_weight_milli` and an integer `scale` Q in 1..2<sup>53</sup> − 1 ("A pool's valuation" below: `binding_mismatch`,
   `valuation_pending_marker`; exit 6, and nothing is written).
4. **W** is the milli of value of Q steps of the pool, as the Runtime weighs a consumption, `c·W/Q` (its scheduling
   contract, "Fixed values written in the pack"): the price's `milli` (the price × κ) × Q, exactly, then rounded by the
   binding's `round` (`floor`, `ceil` or `half_even`, always declared). Q, the block's `name` and `unit` are the
   schedule's: they are read, and never written.
5. **The price** is read as a value reads one (`export values`, step 6): a pending price leaves the valuation `pending`,
   with why (`price_pending` with the price's `pending`, `price_missing`, `price_acceptance_withdrawn`,
   `price_acceptance_changed`); one delivered under an acceptance (provisional, or an accepted verified zero) makes it
   `provisional`, listing the acceptance `price:<pool>` with its `ref` and `until`; otherwise it is `confirmed`.
6. **Price, range and precision**: four reasons, four codes, so that no code holds two reasons (each tells a person
   something else to do):

   | W | Code | Then |
   |---|---|---|
   | of a price below 0 | `valuation_price_negative` (exit 5; fix1) | refused, nothing is written: a pool worth less than nothing says using it brings value in, and no Q changes that, so the suggested scale is `none`; the price is the model's to look at. `milli` and `scale` in the detail, at the pool's `base_weight_milli` |
   | rounds to 0 while the price is above 0 | `valuation_rounds_to_zero` (exit 5) | refused, nothing is written: a W of 0 says using the pool costs nothing, which the price denies |
   | above 1,000,000 once rounded (the price not below 0) | `valuation_out_of_range` (exit 5) | refused, nothing is written: the Runtime refuses such a `base_weight_milli`, so the schedule would not compile |
   | off its exact value by more than the **precision bound** of it | `precision_low` (a warning) | written, and its `precision` recorded; whether Q changes is the resource side's to decide |

   The **precision bound** is `1/200` (0.5 %): the relative error `|W − exact| / exact` may be at most that
   (`valuations.PRECISION_BOUND`). A price of 0 weighs 0 exactly and is none of these.
   The last three carry a **suggested scale**: the least power of ten Q′ (10<sup>0</sup> to 10<sup>15</sup>, within Q's
   range) whose W lies in 0..1,000,000 and within the bound, or `none` when no power of ten does (a price above
   1,000,000 milli a step, or one too small for 10<sup>15</sup> steps), at the pool's `scale`: the tool never suggests a
   scale that does not hold, and never changes Q.

**Every valuation is listed**: a pending one is written `pending` with each reason, as the values are. It writes into the
model folder `out/provenance/valuations/<pool>.json` for each (`acmodel.provenance.v1`, "Provenance": `output`
`valuation:<pool>`; `nodes`, the valuation's node and the price's node, as prices.json has it, pending or not; `result`,
its entry below without `provenance`; `acceptances` when it rests on one). Then `out/valuations.json`
(`acmodel.valuations.v1`), last:

| Member | Value |
|---|---|
| `schema_version` | `acmodel.valuations.v1` |
| `model_id`, `versions` | as in a provenance document |
| `prices` | the prices it weighed in: `file` (`out/prices.json`), `sha256` of its bytes, and its `versions` |
| `exports` | `file` (`exports.json`) and the `sha256` of its bytes (fix1): the acceptances a provisional price rests on are there, as for `out/values.json` |
| `bindings` | `file` (`bindings.json`) and `valuations_sha256` (#466 W4a fix1): the sha256 of the canonical JSON (sorted keys, no whitespace, UTF-8) of the list of `[pointer, binding]` of each valuation binding, in the file's order, its pointer in `bindings.json` (`/bindings/<index>`, which its provenance file names) and the binding as written. It is all the export reads of that file, so a hand entry, a threshold or value binding, a fixed entry or a note elsewhere in it changes nothing of it; a valuation binding's own change, one more or one fewer, or its place does |
| `schedule` | `file` (`schedule.json`, relative to the repository); the scale each valuation read is in its entry |
| `unit_milli` | κ, as prices.json has it |
| `precision_bound` | the precision bound, `1/200` |
| `valuations` | one entry per valuation binding, by `pool_id` (below) |
| `counts` | how many are `confirmed`, `provisional`, `pending`, and `precision_low` |

A valuation's entry: `pool_id`; `valuation` (the resource); `status`, `confirmed`, `provisional` or `pending`; `round`;
`scale`, Q as the pool holds it; `milli`, the price in milli of one step, an exact rational, or null; `base_weight_milli`,
W (an integer, what a binding writes), or null; `exact_weight_milli`, W before rounding, or null; `precision`, null within
the bound, else `{error, bound, suggested_scale}` (the relative error and the bound as exact rationals, the suggested scale
an integer or null for none); `acceptances`, each `{output, ref, until}`; `pending`, each `{reason, item}` it waits for;
and `provenance`, its provenance file.

Where its status shows in the schedule: nowhere. A bound W is written with `valuation_origin: "model"` whether it is
confirmed or provisional. The files have sorted keys, a two-space indent, UTF-8 and LF line ends; a write that fails is
`export_write_failed`; the warnings are each `precision_low`. Nothing is deleted. Without a valuation binding the file
lists none.

## Bindings: `bindings.json`, `bindings check` and `bindings apply`

A binding ties a literal of the resource repository to a threshold of `exports.json` (#424 design 6.3), so that
a number in `schedule.json` or in a pack file has the threshold's provenance. `bindings.json` sits beside
`model.json`. Its file names are relative to the repository, the folder two above the model folder
(`<repo>/ours/model`). A binding of a value (#464 W1) ties a rule's fixed value to a value of exports.json the same
way, and it writes who wrote it: the model. A binding of a valuation (#466 W3) ties the base weight W of a pool's
valuation to the price of a resource of the model, and writes who wrote it too. A hand entry (#466 W4a) records a rule's
fixed value that a person wrote, with its status and its reference: the tool checks it and never writes it. A default
binding (#466 V-a) ties the default of an integer variable of the packs' `control.json` to a constant threshold, in every
declaration of that name, and writes who wrote it.

### Errors and warnings (#466 V-a)

Every problem `bindings check` and `bindings apply` report is one code, and each code is one reason. Which are errors
and which are warnings follows one rule.

**Errors that refuse `apply`** (and give the exit status of `check` and `apply`) are of three kinds:
- **(a) the writer's own input does not hold**: the model's export refuses the number (`export_refused`, and the
  export's own codes), `bindings.json` does not meet the repository or the model (a threshold, value, rule or variable
  it names is not there; one literal, rule or variable named twice), an entry goes round the table it must go through
  (`hand_also_threshold`, `variable_literal_bound`), or a place the writer itself is to write is not clean
  (`file_changed`, `part_file_present`, exit 5);
- **(b) what the Runtime or the Lab would refuse** if the writer wrote it: a number, an origin or a member beside it that
  the Runtime's readers, composer or compiler refuse, or a pack file that `actinglab package fmt --check` refuses
  (`pack_file_not_canonical`), and two declarations of one variable that the write would leave unlike
  (`variable_declarations_differ`): the root check that `actinglab standard-pack check` runs reports such a name
  `variable_conflict`, and no declaration of it applies, though the Runtime refuses no package for it (the root still
  runs);
- **(c) the guards of the overview's rulings**: only the model's export writes `model`, so an origin `"model"` that no
  binding names is `origin_unbound`, an error, though the Runtime refuses nothing of it (and so is `hand_origin_model`).

**The differences `apply` writes** are errors of `check` too, and refuse nothing of `apply`: a literal whose number is
not the model's (`binding_mismatch` `value`: a threshold's number, a value, a W or a default), an absent origin
(`origin_missing`) and an absent limited mark (`limited_missing`). `check` reports such an error, with its exit status,
when the number or the member in the repository has not caught up with the model yet; `apply` is what writes it right.
They are of none of the three kinds above.

**Warnings** never refuse `apply` and leave the exit status 0. They are of two kinds:
- **the first kind: what nobody refuses now, and would be refused once a state changes**, such as a fixed value beside
  a member the compiler refuses on a rule whose package is held (the `held_…` codes, each refused once the hold is
  lifted);
- **the second kind: what neither the Runtime nor the Lab refuses, and the one who writes should look at**: a file that
  is not of the current inputs (`prices_stale`, `values_stale`, `valuations_stale`), a rounding that is not exact
  (`precision_low`), a mark that is not written or not removed (`limited_without_consumes`, `limited_unmodelled`,
  `limited_undecided`).

A new code follows the rule; the codes of #466 V-a are all errors. Each code's entry in `codes.json` says its category
and its exit status, and the description of each warning says its kind; the warnings of the tool's other commands (the
acceptances and estimates of `export prices`, the cross-checks and probes of `economy`, a solve stopped by its budget)
are of the second kind.

### `bindings.json` (`acmodel.bindings.v1`)

| Member | Value |
|---|---|
| `bindings` | a list of `{threshold, file, path}` [`rule_id` or `pool_id`, `note`]: `threshold` is the id of a threshold of `exports.json`, `file` the file that holds the literal and `path` its JSON pointer; or of `{value, file, rule_id, path}` [`note`] (#464 W1): `value` is the id of a value of `exports.json`, `file` is `schedule.json`, `rule_id` its rule and `path` `/fixed_value_milli` (`value_invalid` otherwise; `pool_id` is `member_unknown`); or of `{valuation, file, pool_id, path, round}` [`note`] (#466 W3): `valuation` is the id of a resource of the model, whose exported price W weighs, `file` is `schedule.json`, `pool_id` its pool, `path` `/valuation/base_weight_milli` (`value_invalid` otherwise; `rule_id` is `member_unknown`), and `round` how W is rounded, `floor`, `ceil` or `half_even` (`member_missing` without it; on any other binding `member_unknown`). Each binding names exactly one of `threshold`, `value` and `valuation` (`member_missing` or `member_conflict`, with `expected` the three). |
| `fixed` | a list of `{file, path, reason, ref}` [`rule_id` or `pool_id`, `note`]: a literal that is no quantity, with the reason and a reference (a ruling, a board item) |
| [`hand`] | (#466 W4a) a list of `{rule_id, status, ref}` [`to_replace_with`, `inherited_from`, `note`]: the fixed value of the rule `rule_id` of `schedule.json` is written by hand. Its literal is always that rule's `/fixed_value_milli`, so the entry names no `file` and no `path` (each is `member_unknown`). `status` and `ref` (non-empty texts) say how the number was had and where it comes from, `to_replace_with` what is to replace it, and `note` anything else: opaque texts, stored as written, which the tool never reads (it knows no game and no word of the resource side's vocabulary; their check is the resource side's). `inherited_from` is the id of the rule whose value it inherits, in the shape of a rule id (`id_invalid` otherwise); whether that rule is there and the two values agree is the resource side's check too. Absent means none. See "A value written by hand". |
| [`defaults`] | (#466 V-a) a list of `{threshold, variable}` [`note`]: the default of the integer variable `variable`, in every pack's `control.json` that declares it, is the number of the constant threshold `threshold` of `exports.json`. `variable` is a variable's name, `[a-z][a-z0-9_]{0,63}` as the Runtime's `package-variables` has it (`value_invalid` otherwise). The entry names no `file` and no `path` (each is `member_unknown`): a variable's name is the game root's, and the tool finds every declaration of it. Absent means none. See "A variable's default". |
| [`note`] | |

- **`file`** is relative to the repository: `/`-separated segments of `[A-Za-z0-9_-][A-Za-z0-9_.-]*`, ending
  in `.json`.
- **`rule_id` or `pool_id`**: exactly one of them is there when `file` is `schedule.json` (the game root's
  schedule; otherwise `member_missing` or `member_conflict`, with `expected` naming both), and neither for any
  other file (`member_unknown`).
  - `rule_id` is the `id` of a rule of its `rules`, and `path` is then relative to that rule.
  - `pool_id` is the `id` of a pool of its `pools`, and `path` is then relative to that pool, for example
    `/projection/per_ms` or `/capacity`.
  - For any other file, `path` points into the whole file.
- **One literal**, by its file, rule or pool, and pointer, is named once among the bindings and the fixed
  entries (`model_id_duplicate`, `namespace` `literal`).
- **One rule** (#466 W4a) is named once among the value bindings and the hand entries: a hand entry whose rule a value
  binding names is `hand_also_bound` (exit 1, `binding` and `value` the binding's pointer and value, at the hand entry),
  and a second hand entry of one rule `hand_duplicate` (exit 1, `first_entry`, at the second). A fixed value is the
  model's or a person's, never both. A hand entry's literal, its rule's `/fixed_value_milli`, is no other entry's
  either (fix1): a threshold binding of it is `hand_also_threshold` (exit 1, `binding` and `threshold` the binding's
  pointer and threshold, at the hand entry: `apply` would write the threshold's number into a value a person wrote), and
  a fixed entry of it `hand_also_fixed` (exit 1, `fixed_entry` its pointer, at the hand entry: one number registered
  twice). Each that holds is reported. None is `model_id_duplicate`, which says that an id or a literal is declared
  twice (a binding and a fixed entry of one literal are that). Each is found before any file of the repository is read,
  as a reference is.
- **A threshold** that `exports.json` does not list is `rule_reference_missing` (`expected` `threshold`), and so is a
  value its `values` do not list (`expected` `value`). A default binding's threshold too (#466 V-a).
- **One variable** (#466 V-a) is named once among the default bindings: a second one is `model_id_duplicate`
  (`namespace` `literal`, `id` `variable:<name>`, at the second), one literal named twice. And no threshold binding or
  fixed entry names a literal under `/variables` of a pack's `control.json` (`packs/<folder>/control.json`):
  `variable_literal_bound` (exit 1, `file` and `pointer` the entry's, at the entry). A variable's default goes through a
  default binding, which judges its range and step, writes its origin and keeps the declarations of the name alike. Both
  are found before any file of the repository is read.

### The values

`bindings check` and `bindings apply` run the model for the account state `--state`, as `run` does. They take
each bound threshold's value exactly as `export thresholds` writes it, so a binding holds only an exported
value:
- **What the export refuses** is refused the same way (`export_refused`, exit 5): a threshold that is blocked
  (with the errors that block it), provisional, a constant that read the account state (`per_account`), not an
  integer, or out of range.
- **A `fact_offset` threshold whose live offset read the account state** is `binding_unsupported` (exit 5),
  with the state nodes it read. A fact reference holds one fact plus a constant (#386 CF-4), and the tool never
  writes an account's value as a constant. The scheduler side chooses: a pack publishes the derived fact, or a
  selection document computes it.
- **A bound value** (#464 W1) is computed exactly as `export values` computes it, from the same run and `out/prices.json`
  ("`acmodel export values`", steps 2 to 7), so it holds only what that export writes. With a value binding the prices
  must be current (`export_refused`, `prices_stale`, exit 5; the tool's version counts, so after an upgrade of acmodel
  `export prices` runs again before `check` passes, and until then nothing else of the check, the thresholds included,
  is reported) and every value of exports.json must name what it names (exit 1);
  a value the export refuses is refused the same way, and one it leaves pending is `export_refused` (`pending`, exit 5,
  `output` `value:<id>`, one error per reason, `value` the reason as `<reason>:<item>`, for example
  `price_pending:<pool>` or `price_acceptance_changed:<pool>`). Without a value binding nothing of the values is read.
- **A bound valuation** (#466 W3) is computed exactly as `export valuations` computes it, from the same prices and the
  pool's own scale ("`acmodel export valuations`", steps 2 to 6): prices of other versions are `export_refused`
  (`prices_stale`, `output` `valuations`, exit 5); a price or W the export refuses (`valuation_price_negative`,
  `valuation_rounds_to_zero`, `valuation_out_of_range`, exit 5), and a pool, block or scale it refuses (exit 6), are
  refused the same way; one whose
  price is pending is `export_refused` (`pending`, exit 5, `output` `valuation:<pool>`, `path` `bindings.json`, at the
  binding, one error per reason, `value` `<reason>:<resource>`); a W off by more than the precision bound is the warning
  `precision_low`, with the suggested scale. A valuation names a resource of the model (`rule_reference_missing`,
  `expected` `resource`, exit 1).
- **A default binding's threshold** (#466 V-a) is taken as for a threshold binding, the same refusals included (a
  blocked or provisional threshold that is not accepted refuses the whole `apply`), and only in the `constant` form: one
  of the `fact_offset` form is `binding_mismatch` (`form`, `path` bindings.json, at the binding's `threshold`), since a
  default holds one integer, never a fact plus an offset. Nothing else of the model is read for it: no value, no price.

### A value's rule (#464 W1)

A value binding writes two members of its rule: `fixed_value_milli`, the value, and `fixed_value_origin: "model"`, who
wrote it (the Runtime's `standard-pack-schedule` reads both; only Provenance reads the origin). For each:
- **The value.** An integer at `/fixed_value_milli` that is not the computed value is `binding_mismatch` (`value`,
  `expected` and `found`, at the literal); an absent one too (`value`, no `found`, at the rule). Either is a difference
  `apply` writes. A member that holds no integer is `binding_mismatch` (`literal_missing`, `found` its JSON type), and so
  is a `rule_id` that names no rule: `apply` refuses both.
- **The origin**, as the Runtime's `standard-pack-schedule` reads it: absent is the pack's, `"model"` beside a
  `fixed_value_milli` the model's, and any other value invalid (the Runtime refuses the schedule). A rule without
  `fixed_value_origin` is `origin_missing` (at the rule): a difference `apply` writes, inserting `"model"`. A rule whose
  origin is anything else than `"model"` (a text such as `pack`, or another JSON type) is `origin_invalid` (`found`, at
  the member): `check` reports it and `apply` refuses it, writing nothing. The tool never rewrites an origin: who wrote
  the number is a person's to say (remove the member, and `apply` inserts `"model"`; or remove the binding).
- **The declared cost.** The value's `cost_paid_by_pool`, as a set, must be the pools of the rule's `consumes`
  (`value_consumes_mismatch`, `expected` and `found` sorted, at the rule's `consumes` or the rule): what the rule
  declares it consumes is what the Runtime takes off by the pools' valuation, so the value leaves out exactly that.
- **The word.** `schedule.json`'s `requires` must hold `benefit_fixed_value` (`requires_word_missing`, at `/requires`, or
  at the document without one). The tool never adds it.
- **The limited mark** (#466 W3; the Runtime's `standard-pack-schedule`, "The limited mark": whether a limit counts a
  rule's runs is the model's to say). Fix2 (the coordinator's reading of 11-22, from the owner's ruling 138 behind the
  Runtime's capped order): limited is a task that, done once in the period, brings nothing more if done again; a task
  whose income has a weekly or monthly cap that one run is far from filling is repeatable. So a value is **limited** when
  one run of its rule uses up a `limit` rule of the model: the run's executions of the activities the limit counts (the
  limit's `subject` and the activities of its `shared_with`, as the economy counts them; for each, the value's terms'
  `times` per run, "`acmodel export values`" step 4, summed) are at least the limit's `max` (`rule:<limit>`, as the run
  shows it, whatever its status). One execution a run under a limit of three a day leaves the rule repeatable. A
  resource's term shows no activity, so a value of resources only is never limited, and an income cap never marks a
  value: the tool does not judge whether one run fills a cap. A limit whose `max` is no one number (blocked, per
  account, a range) decides nothing: the warning `limited_undecided` (`limit`, `reason` `blocked`, `per_account` or
  `not_single`, at the rule; one a limit), and no mark is written or removed for it. The Runtime gives the mark to a
  consumer of a regenerating pool only ("What a resource repository writes"), so:
  - a limited value whose rule declares `consumes` (a non-empty list) and has no `limited`: `limited_missing` (exit 6,
    `limited_by` the limit rules one run uses up, sorted, at the rule), a difference `apply` writes, `"limited": true`;
  - a limited value whose rule declares no `consumes`: the warning `limited_without_consumes` (`limited_by`, at the
    rule); nothing is written, and a mark the rule writes stays;
  - a rule that writes `"limited": true` while its value is not limited and no limit that counts it is undecided: the
    warning `limited_unmodelled` (at the mark); it is never removed;
  - a `limited` that is not `true` (the Runtime refuses anything else): `limited_invalid` (exit 6, `found`, at the
    member), which `apply` refuses and never rewrites.
  The mark has no origin member: the Runtime's contract gives it none.
- **What the Runtime refuses beside the value** (#466 W4a): `"maintenance": true`, `"realization": true` and a
  `produces` entry on a pool with a valuation block or the pending marker refuse `check` and `apply`, one code each. On
  a held rule the last three (the realization mark, a valuation block, the pending marker) are warnings; `"maintenance":
  true` stays an error, held or not ("Fixed values the Runtime refuses").
- **Inserting.** A member the rule lacks is inserted right after another: `fixed_value_milli` after `package_id`,
  `fixed_value_origin` after `fixed_value_milli`, `limited` after `fixed_value_origin` (consecutive absent members after
  one present member go in at once, in that order). Each is written in the
  style of the member it follows: the separator that follows it, a comma with the whitespace before and after it (so a
  line end and an indent, CRLF or LF as the file has them), then the key, that member's own colon with its whitespace,
  and the value. When no member follows it (it is the last member of its object), the separator copied is the one
  that precedes it, between the member before it and its key (#466 W3 fix1), and the new members go in right after its
  value, before the object's closing brace: still the file's own bytes, never a guess. A rule without that member, or
  one where it is the only member of its object, has no separator to copy: `insert_style_unknown` (at the rule), and
  nothing is guessed.
- **Nothing is removed.** A value that becomes pending, or a binding that is gone, leaves the rule as it is: the tool
  reports, and a person writes the value by hand and its origin then.

### A pool's valuation (#466 W3)

A valuation binding writes two members of its pool: `base_weight_milli` inside the `valuation` block, W, and
`valuation_origin: "model"` after the block, who wrote it (the Runtime's `standard-pack-schedule`, "Provenance": only
`"model"`, and only beside a block; it requires `benefit_fixed_value`). Which pools are bound is the resource side's to
say: the tool knows no game and no kind of pool. For each:
- **The pool and its block.** The pool must be there (`binding_mismatch` `literal_missing`, at `/pools`), no slot
  (`slot`), and its `valuation` a block: the pending marker `"pending"` is `valuation_pending_marker` (exit 6, at the
  member: it has no scale, and the tool never makes a block, whose `name`, `unit` and `scale` are the resource side's);
  an absent `valuation` or one that is no object is `literal_missing` (`found` its JSON type), and so is a block without
  an integer `base_weight_milli`. Its `scale` Q must be an integer in 1..2<sup>53</sup> − 1 (`binding_mismatch` `scale`,
  `found`, at the member, or at the block without one). Each refuses `check` and `apply` (exit 6).
- **W.** An integer that is not the computed W is `binding_mismatch` (`value`, `expected` and `found`, at the literal): a
  difference `apply` writes in place. Q, `name`, `unit` and `gap` are never written.
- **The origin**, as the Runtime reads it: absent is the pack's, `"model"` beside a block the model's, anything else
  refused. A pool without `valuation_origin` is `origin_missing` (`valuation`, `pool_id`, at the pool), a difference
  `apply` writes, inserting `"model"` right after the block, as "A value's rule" inserts (its "Inserting"): with the
  separator that follows the block, or, when the block is the pool's last member (as a pool usually ends, and as the
  Runtime's contract has it), the one that precedes it (#466 W3 fix1); `insert_style_unknown` (anchor `valuation`, at
  the pool) only when the block is the pool's only member. Another origin is `origin_invalid` (`found`, at the
  member): `check` reports it, `apply` refuses it and writes nothing, and the tool never rewrites it.
- **The word.** `schedule.json`'s `requires` must hold `benefit_fixed_value` (`requires_word_missing`), as for a value.
- **Price, range and precision** are those of `export valuations` (step 6 there): `valuation_price_negative`,
  `valuation_rounds_to_zero` and `valuation_out_of_range` refuse `check` and `apply`; `precision_low` is a warning, W is
  written, and `apply`'s
  `changed` shows its `precision`.
- **Nothing is removed**, as for a value.

**The origin guard**, always on (in `check`, with or without `--strict`, and in `apply`): `schedule.json` is read
whenever it is there, and each of its rules whose `fixed_value_origin` is `"model"` must be named by a value binding,
and each of its pools whose `valuation_origin` is `"model"` by a valuation binding (#466 W3): `origin_unbound` (exit 6,
`member` the origin member, with `rule_id` or `pool_id`, at the member). Only the model's export writes `model`; a number
written by hand carries no origin member (the Runtime refuses any origin but `"model"`). A rule a hand entry names is
`hand_origin_model` instead (#466 W4a, below): one reason, one code. The guard covers the packs too (#466 V-a): every
`packs/<folder>/control.json` is read, and each declaration whose `default_origin` is `"model"` must be of a variable a
default binding names (`origin_unbound`, `member` `default_origin`, with `variable`, `path` that control.json, at the
member). The Runtime refuses none of these; each is an error by the ruling this guard holds ("Errors and warnings", (c)).

### A value written by hand (#466 W4a)

A hand entry records that a person wrote a rule's fixed value: how (`status`) and from what (`ref`), and what is to
replace it (`to_replace_with`). It is the other half of the bindings' record of where each fixed value comes from: a value
binding says that the model wrote it, a hand entry that a person did. `check` and `apply` read `schedule.json` whenever a
hand entry is there, and for each:
- **The value is there.** The rule `rule_id` writes an integer `fixed_value_milli`: a rule without the member is
  `hand_value_missing` (exit 6, at the rule): a hand entry registers a value, the tool never writes one. A `rule_id` that
  names no rule, or a member that holds no integer, is `binding_mismatch` `literal_missing` (at `/rules`, or `found` its
  JSON type at the member), as for a value binding.
- **The value is one the Runtime compiles** (fix1): in 1..2<sup>53</sup> − 1 (the Runtime's `scheduling/README.md`,
  "Fixed values written in the pack": a value of 0 is no value; its compiler refuses any other, `limit_exceeded`).
  Otherwise it is `hand_value_out_of_range` (exit 6, `found` the value, at the member) on a rule whose package is not
  held. On a rule whose package `schedule.json` holds (`held`), which the composer leaves out of the catalog, the
  compiler refuses nothing today: there it is the warning `held_hand_value_out_of_range` (exit 0, the same values, at the
  member; fix3), the error once the hold is lifted, as for the conflicts ("Fixed values the Runtime refuses"); `apply`
  writes. A value binding's number below 1 stays `value_not_positive`, held or not: the writer never writes a bad
  number. A literal above 2<sup>53</sup> − 1 the strict reader refuses before (`model_file_invalid`,
  `integer_out_of_range`), so what either code reports is 0 or below.
- **No origin.** A value written by hand carries no `fixed_value_origin` (the Runtime reads that as the pack's).
  `"model"` is `hand_origin_model` (exit 6, at the member): only the model's export writes `model`, and then a value
  binding names the rule, not a hand entry. Any other origin is `origin_invalid` (`found`, without `value`), which the
  Runtime refuses.
- **What the Runtime refuses beside it**, as for a value binding (below).
- **The word.** `schedule.json`'s `requires` holds `benefit_fixed_value` (`requires_word_missing`), as for a value.
- **Nothing is written.** `apply` refuses each of these problems as `check` reports them, and writes nothing then; it
  never writes a hand entry's value, its origin or anything else of its rule.
- **`data.hand`** of `check` shows each entry without a problem: `entry`, `rule_id`, `literal` (the value as the rule
  holds it), `status`, `ref`, and `to_replace_with`, `inherited_from` and `note` when written.

### Fixed values the Runtime refuses (#466 W4a)

A fixed value that a value binding binds (whether the rule holds one yet or `apply` would insert it) or a hand entry
registers must be one the Runtime takes. The Runtime refuses it beside three members of its rule, so `check` reports each
and `apply` refuses each, writing nothing (what the tool guarantees, and the one case it leaves to the Runtime's composer,
are below: "What the tool guarantees, and what it leaves to the composer"). Each situation is one code,
with `path`, `entry` (the binding's or the hand entry's pointer), `value` (a value binding's) and `rule_id`, at the member:
- **`"maintenance": true`**: `fixed_value_beside_maintenance` (exit 6, at `maintenance`). The Runtime's reader of
  `schedule.json` refuses a fixed value on a rule that declares itself maintenance (its `standard-pack-schedule`, the
  reader's table and "The fixed value"), and then the whole file.
- **`"realization": true`**: `fixed_value_beside_realization` (exit 6, at `realization`). The composer writes
  `benefit_realization: true` from it, and the compiler refuses a fixed value beside it (`fixed_value_conflict`, its
  case (b); the Runtime's `scheduling/README.md`, "Fixed values written in the pack", "Refused at compile time").
- **A `produces` entry on a pool whose `valuation` is a block**: `fixed_value_beside_priced_product` (exit 6, `pool_id`,
  at the entry); **or the pending marker `"pending"`**: `fixed_value_beside_pending_product` (exit 6, likewise). The
  compiler refuses both (`fixed_value_conflict`, its case (a)): the rule would have two values, its fixed one and its
  priced effects, and neither may silently win. One error for each such entry. A `produces` entry on a pool without a
  valuation is no conflict: the compiler takes it.

Only `true` marks, as the Runtime's reader takes the two members; any other value of either is refused by the Runtime
whatever the fixed value, and is the validator's. **A held rule.** The composer leaves the rules of a package that
`schedule.json` holds (`held`) out of the catalog, so the compiler never sees them and refuses nothing of theirs today:
on such a rule the last three are the warnings `held_fixed_value_beside_realization`,
`held_fixed_value_beside_priced_product` and `held_fixed_value_beside_pending_product` (exit 0, the same values), each the
error once the hold is lifted; `apply` writes. The reader reads every rule, so `fixed_value_beside_maintenance` stays an
error on a held one. The tool reads no instance and no server: a rule whose package is not held counts as composed.

### A variable's default (#466 V-a)

A default binding writes two members of every declaration of its variable in the packs' `control.json`: `default`, the
threshold's number, and `default_origin: "model"` right after it, who wrote it (the Runtime's
`contracts/package-variables.md`, "The declaration" and "The default's origin": `default_origin` is optional and only the
word `"model"`; only the provenance listing of `standard-pack check` reads it). `min`, `max`, `step`, `unit`, `title`,
`help` and `block` are the pack author's, read and never written, and so are the defaults of the other three types.

- **Where.** The tool reads every `packs/<folder>/control.json` of the repository (in the order of the folder names; a
  folder whose name ends in `.part`, which an interrupted adoption leaves, is skipped; a folder without a control.json
  is no pack and is passed by), each with the strict reader (`model_file_invalid`, `format` `json`). Of each it needs an
  object whose `variables`, when there, is a list of objects, each with a string `name` (`type_invalid`,
  `member_missing`); the rest of a declaration is judged only when a default binding names it. A declaration is the
  binding's when its `name` is the binding's `variable`.
- **One name, one variable.** A variable's name is the game root's: several packages may declare it, and then only with
  byte-identical declarations (each entry in compact JSON, member order included; the Runtime's "Shared names and the
  root check", `variable_conflict`). So the tool writes every declaration of the name, the same bytes into each. No pack
  declaring it is `variable_unknown` (exit 6, at the binding's `variable`): bindings.json does not meet the repository.
  One file declaring it twice is `variable_declared_twice` (exit 6, `first`, at the later `name`; the Runtime refuses the
  package, `variable_name_taken`), and none of that file's declarations is judged. Written, the declarations must be
  alike: one that would differ from the first, in compact JSON, with the default the number and the origin `"model"` in
  its place or right after the default, is `variable_declarations_differ` (exit 6, `first_path`, `first_ref`, at the
  declaration). Only the default and an absent origin are what the write makes alike; any other member, or a
  `default_origin` at another place, is the pack author's to align.
- **The declaration**, judged as the Runtime's reader judges an integer variable (`parse_package_variables`,
  `integer_variable`): `type` `integer` (`variable_not_integer`, exit 6, `found`, at the type, or at the declaration
  without one); a range that holds a value (`variable_range_invalid`, exit 6, `member` and `found`, the first of: `min`
  or `max` absent or no integer, `step` written and no integer, `min` above `max`, `step` below 1; at the member, or at
  the declaration when `min` or `max` is absent); a `default` that is an integer (`binding_mismatch` `literal_missing`,
  `found` its JSON type, at the default, or at the declaration without one: the tool writes into the default the author
  wrote and never adds one).
- **The number** must be one the Runtime takes as that default: in `min..=max` (`default_out_of_range`, exit 5, `min`,
  `max`, `expected`) and on a step from `min`, `(number − min) % step == 0` (`default_off_step`, exit 5, `min`, `step`,
  `expected`), each at the default. The tool never rounds it or clamps it: the declaration's range and step, or the
  model's number (its derive, the threshold's `round` in exports.json), change. A default that is not the number is
  `binding_mismatch` (`value`, `expected`, `found`, at the default): a difference `apply` writes in place.
- **The origin**, as the Runtime reads it: absent is the pack's, `"model"` the model's export's, anything else refused.
  A declaration without `default_origin` is `origin_missing` (`threshold`, `variable`, at the declaration), a difference
  `apply` writes, inserting `"model"` right after `default`, as "A value's rule" inserts (its "Inserting"): with the
  separator that follows the default, or, when it is the declaration's last member, the one that precedes it;
  `insert_style_unknown` (anchor `default`, member `default_origin`) only when it is the only member. Another origin is
  `origin_invalid` (`found`, at the member), which `apply` refuses and never rewrites. The place is fixed, so that the
  declarations of a name stay alike.
- **The canonical form.** Each control.json that declares a variable a default binding names must be in the canonical
  serialization of the Runtime's `actinglab package fmt` (its `contracts/package-reference.md`, "The canonical
  serialization": UTF-8 without a byte-order mark, two-space indentation, one member or element per line, `": "` after a
  member name, `{}` and `[]` when empty, the members in their order, only what JSON requires escaped, LF line ends, the
  last line's too): `pack_file_not_canonical` otherwise (exit 6, at the document). `package fmt --check` (which a
  resource repository's CI may run on every pack) and the `format` step of `resource verify` refuse such a file, and the
  write changes only the bytes it must, so the file would stay so; fix it apart, with `actinglab package fmt --package packs/<folder>` in a commit of its own. The
  tool only compares with that form (its own copy of it is `bindings/canonical.py`); it never rewrites a file into it.
- **Units.** The tool checks no dimension and no unit: a threshold bound to a default is one integer, as for a literal
  of a policy file. A variable whose `unit` is a time word holds milliseconds (the Runtime's "The declaration"), so the
  threshold used as its default says its unit in its `note` in exports.json.
- **Nothing is removed**, as for a value: a binding that is gone, or a threshold that becomes pending, leaves the
  declarations as they are, `default_origin` included; the tool reports. A hand-written default is a declaration
  without `default_origin`, as the Runtime reads it, and is registered nowhere.
- **A package change.** The package's content hash covers its `control.json` (the Runtime's "The default's origin"), so
  a written default or origin changes the package: once installed, a policy suspension of it (or of a package it is a
  layer of) lifts at its next lift check (the Runtime's `contracts/policy-suspension.md`, "Lifting (R19)"). The tool adds
  no code for it; `apply`'s `changed` lists each declaration it writes, by file, for the pull request to name.

### What the tool guarantees, and what it leaves to the composer (#466 W4a fix1)

The tool reads `schedule.json` member by member: the literals the entries name and the members beside them, the
origins, `requires` and `held`, and under `--strict` or `--strict-values` the literals and fixed values they scan; and
(#466 V-a) each pack's `control.json`, of which only the variables' names and origins, and the bound declarations whole.
It does not compose. What `check` passes, and what `apply` writes, holds this, each as the sections above say:
- **The numbers.** A bound threshold's literal is its exported value or offset, where its form may sit. A bound value is
  the number `export values` computes from the same run and the current prices, at least 1. A bound W is the number
  `export valuations` computes from the pool's own scale Q, of a price not below 0, above 0 when the price is, and at
  most 1,000,000. One that is refused or pending is never written. A value written by hand is an integer in
  1..2<sup>53</sup> − 1 (on a held rule one outside it is a warning, fix3, since the Runtime does not compile it yet),
  and the tool never writes it. A variable's default (#466 V-a) is the number of a `constant` threshold, the export's,
  in its declaration's `min..max` on a step from `min`, in an `integer` declaration whose range holds; never rounded or
  clamped.
- **Who wrote them.** A bound value or W stands beside the origin `"model"`, inserted when absent; another origin is
  refused and never rewritten; no `"model"` origin of `schedule.json` is left without its binding; a value written by
  hand carries none. Each rule's fixed value is named once: by a value binding or by a hand entry, and a hand entry's by
  no threshold binding and no fixed entry. A bound default stands beside `default_origin: "model"`, right after it;
  no `"model"` default origin of any pack is left without its default binding; a variable's default is bound only by a
  default binding, never by a threshold binding or a fixed entry, and each variable by one.
- **What the Runtime reads them under.** `requires` holds `benefit_fixed_value` whenever a value or a valuation is bound
  or a hand entry is there (the tool never adds it); a bound value's rule `consumes` exactly its `cost_paid_by_pool`;
  its limited mark is `true` or absent, and written where the model counts the value as limited on a consumer. Every
  declaration of a bound variable is written, one per file, and all of them are alike once written, as the Runtime's
  root check requires of a name.
- **The bytes.** Only the bound literals and the inserted members change, each insertion in the file's own style
  (`insert_style_unknown` otherwise, and nothing is guessed); the edited bytes read back as the document the edits make,
  and a file another writer changed meanwhile is not written. A control.json that declares a bound variable is in the
  canonical serialization before (`pack_file_not_canonical`) and after: before anything is written, the edited bytes
  of each such file are checked in memory to be that serialization, and every two declarations of a name that were
  alike before to be alike after (a defect otherwise, `command_crashed`, and nothing is written). A part another write
  left beside a file to write is never written over, nor removed (`part_file_present`), and what fails removes only the
  parts of this run.
- **The conflicts above.** No bound or hand-written fixed value stands beside `"maintenance": true`, `"realization":
  true` or a `produces` entry on a pool with a valuation block or the pending marker (on a held rule the last three are
  warnings, since the Runtime does not compose it yet).

**One case the tool does not read: a fixed value on a rule whose package is maintenance-role.** The Runtime's composer
judges a rule's benefit only when the rule does not declare itself maintenance and its package is not maintenance-role
(`judged`), and when a rule it does not judge writes `fixed_value_milli` it refuses the whole schedule
(`schedule_invalid`, at that rule's `fixed_value_milli`; `read_game`), a held rule too, since it reads the file before it
leaves the held rules out. Which packages are maintenance-role it derives from the game root's own files
(`standard_pack_maintenance_packages`): the entries of `maintenance.json` (the bundle's `maintenance[]` is built from
it), the `features` of `pages.json`, the handlers and `then.run` packages of `interrupts.json`, and the edges and the
recovery chain of `navigation.json`. The tool reads none of them, on purpose: reading a package's role again would make a
second copy of the composer's rule, and the two would sooner or later disagree. This case is checked where the composer
itself runs, the one function the Runtime's scheduler workbench, check-config and `actinglab standard-pack check|compose`
all call: a resource repository merges a change only after its local validation admits the head commit, and that
validation runs the repository's bundle build, with `actinglab standard-pack check` on the installed game root (the
same build makes every resource version); the Runtime composes it again when it loads it. No other check copies the
composer's rule either: the resource repository's static check (#466 W4b) leaves this case to that validation too. A
rule that declares `"maintenance": true` itself
is the tool's (`fixed_value_beside_maintenance`, above). Whether `schedule.json` is valid as a whole stays the
validator's ("Reading the files").

### Reading the files

- Every file an entry names is read once, as strict JSON (see "Reading JSON"), and `schedule.json` whenever it is
  there, for the origin guard (#464 W1), and whenever a hand entry is there or `--strict` or `--strict-values` is given
  (#466 W4a; then a missing file is `model_file_invalid`). A refusal is `model_file_invalid`, with `format` `json` for a pack file and
  `actingcommand.schedule.v1` for `schedule.json`.
- Every pack's `control.json` (`packs/<folder>/control.json`, a folder ending in `.part` skipped) is read too, always
  (#466 V-a): the default bindings and the origin guard over the packs read them all, so one that the strict reader
  refuses refuses the whole `check` (exit 1). Of each the tool needs an object whose `variables`, when there, is a list
  of objects each with a string `name` ("A variable's default").
- The tool needs only pointers and literals. Whether `schedule.json` is valid as a whole is the validator's
  job (`actinglab`, resource CI).
- Of `schedule.json` it needs `schema_version` `actingcommand.schedule.v1`, and `rules` and `pools` (each
  absent means none) that are objects with distinct string `id`s.

### Where a literal may sit

| Threshold | Its literal |
|---|---|
| `constant` | any JSON integer, except the offset of a fact reference that is the `value` of a `fact` predicate. The offset of a fact reference elsewhere (a `resource_projection` predicate's `value`, a pool's `capacity`, #386 CF-5) takes a constant. |
| `fact_offset` | the `offset` of a fact reference `{"type": "fact", "fact_key": B, "offset": N}` that is the `value` of a `fact` predicate `{"kind": "fact", "fact_key": A, "comparison": …, "value": …}`. A must be the threshold's `fact`, and B its `reference_fact`. |

The comparison is not compared: a rule may test the other side of a threshold (`less_than` where the threshold
says `greater_than_or_equal`).

### `acmodel bindings check <model> --state <file> [--strict] [--strict-values]`

- **Each bound literal** equals its threshold's value (`constant`) or offset (`fact_offset`). Otherwise it is
  `binding_mismatch` (exit 6), with `reason`:
  - `value`, with `expected` and `found`, at the literal;
  - `fact_key` or `reference_fact`, with `expected` and `found`, at the fact key;
  - `form`, at a literal that cannot hold the threshold's form;
  - `literal_missing`, when the rule, the pool or the pointer names no integer. Fixed entries are checked for
    this too.
  - `slot`, when `pool_id` is a slot resource of the model (a resource with an active hard cap whose `value` is
    0; see "Slots" under "The economy", #424 ACM-PRICE 3.1), at the pool (`/pools`, when no pool has that id). A
    slot is no Runtime pool and its price is a diagnosis only, so neither a binding nor a fixed entry may name it.
    `bindings apply` refuses it the same way.
- **`--strict`** also reads `schedule.json`. It refuses every integer literal that a `fact` or
  `resource_projection` predicate of one of its rules compares with, and every quantity of one of its pools,
  when the literal is neither bound nor fixed (`binding_unbound_literal`, exit 6, with `rule_id` or `pool_id`).
  So no number without provenance reaches the schedule.
  - These literals are, of a `fact` predicate, its typed value (`value/value`) or its fact reference's offset
    (`value/offset`); of a `resource_projection` predicate, its `value` or its fact reference's offset
    (`value/offset`, #386 CF-5).
  - The quantities of a pool (#424 ACM-POOL) are its `capacity`, or its fact reference's offset
    (`capacity/offset`, #386 CF-5), its projection's `projection/amount` and `projection/per_ms` (a
    projection of kind `none` has neither), and its two water lines (#424 RL-M1; see "Stop lines and hard
    lines"): its `stop_line` and its `hard_line`, each a constant (`stop_line`, `hard_line`) or its fact
    reference's offset (`stop_line/offset`, `hard_line/offset`). A binding or a fixed entry names them by
    `pool_id`.
  - Other literals are not scanned: `max_age_ms`, counts and budgets, a pool's `value_source`, `group_delay` and
    `valuation`, and the pack files. They are bound when a threshold covers them (a valuation's W by a valuation
    binding, #466 W3).
  - The errors come in document order, the rules' before the pools'.
- **`--strict-values`** (#466 W4a) also reads `schedule.json`, and refuses every rule of it that writes
  `fixed_value_milli` (a held package's rule too) and that neither a value binding nor a hand entry names
  (`fixed_value_unregistered`, exit 6, `rule_id`, at the member, in file order): so every fixed value has a recorded
  origin, the model's or a person's. It is apart from `--strict`, which scans the predicates' and the pools' literals
  and not the fixed values: either flag may be given without the other. That no rule is named twice holds with or
  without it (`hand_also_bound`, `hand_duplicate`; two value bindings of one rule name one literal,
  `model_id_duplicate`), so under the flag each fixed value is in exactly one value binding or one hand entry.
- **Each bound value** (#464 W1) is checked as "A value's rule" says: its value and its origin (a differing value and an
  absent origin are differences `apply` writes; another origin is `origin_invalid`), its declared cost, the word, its
  limited mark (#466 W3), what the Runtime refuses beside it (#466 W4a), and whether `apply` could insert what is absent.
  The origin guard runs too.
- **Each hand entry** (#466 W4a) is checked as "A value written by hand" says.
- **Each bound valuation** (#466 W3) is checked as "A pool's valuation" says: its pool, block and scale, W and the
  origin, the word, its range and precision, and whether `apply` could insert the origin.
- **Each default binding** (#466 V-a) is checked as "A variable's default" says, in every declaration of its variable:
  the declaration, the number, the default and the origin (a differing default and an absent origin are differences
  `apply` writes), the declarations alike once written, the canonical form of each file that declares it, and whether
  `apply` could insert the origin. The origin guard covers the packs' `default_origin`.
- **A part already there** (#466 V-a): beside a file with a difference `apply` writes, a `<file>.part` that another
  write left is `part_file_present` (exit 5, `path` the file, `part` the part), as `apply` refuses it ("Writing").
- **It writes nothing.** Every problem is reported at once, and the exit status is the first error's. The warnings
  (`precision_low`, `limited_without_consumes`, `limited_unmodelled`, `limited_undecided` (#466 W3 fix2), the three
  `held_fixed_value_beside_…`, #466 W4a, and `held_hand_value_out_of_range`, fix3) are reported with the errors too.
- **`data`** holds `path`, `model_id`, `state`, `repo`, `strict` and `strict_values` (#466 W4a), and:
  - `bindings`: each with `entry` (its pointer in `bindings.json`), `threshold`, `form`, `file`, [`rule_id` or
    `pool_id`], `path` and `literal`; a value binding (#464 W1) with `entry`, `value`, `file`, `rule_id`, `path`,
    `literal` and `origin` (as the rule holds them, null when absent), `milli` (the value as `export values` computes
    it), `status` (`confirmed` or `provisional`), `acceptances` (each `{output, ref, until}` it rests on: what to look at
    again, and when), `partial` and `exclude` (what it leaves out, each with its reason), `limited` (whether the model
    counts it as limited, #466 W3), `limited_by` (the limit rules one run uses up, sorted; fix2) and `limited_undecided`
    (the limits that count it but decide nothing, each `{limit, reason}`, sorted by limit; fix2); a valuation binding (#466
    W3) with `entry`, `valuation`, `file`, `pool_id`, `path`, `round`, `literal` (W as the pool holds it), `origin` (null
    when absent), `weight` (W as `export valuations` computes it), `scale` (Q as read), `status`, `acceptances` and
    `precision` (null within the bound, else `{error, bound, suggested_scale}`);
  - `fixed`: each with `entry`, `file`, [`rule_id` or `pool_id`], `path`, `literal`, `reason` and `ref`;
  - `hand` (#466 W4a): each hand entry without a problem, with `entry`, `rule_id`, `literal`, `status`, `ref`, and
    `to_replace_with`, `inherited_from` and `note` when written; empty without hand entries;
  - `defaults` (#466 V-a): each default binding, with `entry`, `threshold`, `variable`, `value` (the threshold's
    number), `status` (`confirmed` or `provisional`), `acceptances` (the `{output, ref, until}` it rests on, empty when
    confirmed), `min`, `max` and `step` (as the declarations hold them, `step` 1 when absent) and `declarations`, each
    `{file, pointer, literal, origin}` (the file as bindings.json would name it, the declaration's pointer, its default
    and its origin, null when absent); empty without default bindings;
  - `control_files` (#466 V-a): how many packs' `control.json` it read;
  - with `--strict`, `literals`: how many literals it scanned, those of the rules' predicates and the pools'
    quantities;
  - with `--strict-values` (#466 W4a), `fixed_values`: how many rules of `schedule.json` write `fixed_value_milli`;
  - `coverage` (#424 ACM-PRICE PRICE-4a; addendum 2.1 §3.1): the four classes as `export prices` delivered them, read back
    from `out/prices.json` (its reader checks it by its own version, `acmodel.prices.v2` or `acmodel.prices.v1`, as for
    `verify prices`: `model_file_invalid`; a file of another model is `value_invalid` at `/model_id`, `format` its own
    version), as the repository's `schedule.json` meets them; null when no prices were exported. It holds `file`;
    `current`, false when the file was written for other versions of the model (its `versions` differ: the warning
    `prices_stale`, with the `members` that differ, which never changes the exit status); `pools`, each pool of
    `schedule.json` with its `class`, `status`, `reasons`, `price` and `pending` (a pool the model lacks, or a slot, is
    `unknown`, `not_in_model` or `slot`, and `pending`); `rules`, each rule of `schedule.json` that declares `produces`
    or `consumes`, with the pools they name (`pools`), the worst class among them (covered, then verified zero, then
    structural gap, then unknown) and their worst status, and the pools whose price is pending (`pending`); and `counts`:
    the pools and the rules of each class, and the model's own counts (`model`). It computes no steady state: that is the
    export's;
  - `values` (#464 W1): whether `out/values.json` is of the current inputs, `{file, current, stale}`: `stale` lists what
    differs of the model's versions (`rules`, `data`, `tool`), the bytes of `out/prices.json` (`prices`; also when it is
    gone) and the bytes of exports.json (`exports`), each by what the file records; a file that is not current is the
    warning `values_stale` (it never changes the exit status: the literals are compared with the values computed now);
    null without the file. A file of another model is `value_invalid` at `/model_id`;
  - `valuations` (#466 W3): whether `out/valuations.json` is of the current inputs, `{file, current, stale}`: `stale`
    lists what differs of the model's versions (`rules`, `data`, `tool`), the bytes of `out/prices.json` (`prices`), of
    exports.json (`exports`, fix1: an acceptance a price rests on withdrawn or changed), the valuation bindings of
    `bindings.json` (`bindings`, by the file's `valuations_sha256`; #466 W4a fix1: the rest of that file does not count),
    and `scale` when a pool no longer holds the scale a valuation read; not current is the warning `valuations_stale` (it
    never changes the exit status); null without the file.
- **The provenance classes** of `acmodel check` (warnings, or errors under `check --strict-provenance`) are not
  read here: `--strict` concerns the literals of the schedule only.

### `acmodel bindings apply <model> --state <file>`

- **It writes each bound literal that differs from its threshold.** Only the literal's bytes change. A
  position-tracking scanner finds them, so line ends (CRLF stays CRLF), spacing and every other byte stay as
  they are.
- **And each bound value** (#464 W1): its value, replaced in place or inserted, and its origin `"model"`, inserted when
  the rule has none ("A value's rule"; an origin is never replaced), and `"limited": true` where `limited_missing` says so
  (#466 W3); no other byte changes, and no member is removed.
- **And each bound valuation** (#466 W3): W, replaced in place, and `valuation_origin: "model"`, inserted after the block
  when the pool has none ("A pool's valuation"); Q is never written.
- **And each default binding** (#466 V-a): the number, replaced in place in the `default` of every declaration of its
  variable, and `default_origin: "model"`, inserted right after the default when the declaration has none ("A
  variable's default"); no other member of a declaration is written.
- **It refuses everything `check` refuses but a differing value, W or default, an absent origin and an absent limited
  mark**, and then writes nothing: a pending or refused value, valuation or threshold, any one of them, an origin other
  than `"model"` (`origin_invalid`) or a limited mark that is not `true` (`limited_invalid`), refuses the whole apply, and
  so does a hand entry's problem, a fixed value the Runtime would refuse (#466 W4a: "A value written by hand", "Fixed
  values the Runtime refuses"), a declaration or a number the Runtime would refuse, a control.json that is not canonical
  (#466 V-a) and a part already there (`part_file_present`). The warnings (`precision_low`, `limited_without_consumes`,
  `limited_unmodelled`, `limited_undecided`, the three `held_fixed_value_beside_…`, `held_hand_value_out_of_range`)
  refuse nothing; they are
  reported. It does not scan for unbound literals or unregistered fixed values; `check --strict` and `check
  --strict-values` do that afterwards. It never writes a hand entry's value.
- **Before anything is written**, the edited bytes of each file are read back with the strict reader and must be
  exactly the document the edits make: the file as read, with each changed literal and each inserted member in its
  place, member order included. The edited bytes of each control.json that declares a bound variable must be in the
  canonical serialization, every two declarations of a variable, in all the packs, that were alike in compact JSON
  before must be alike after (#466 V-a), and every declaration of a bound variable must be alike after, also where
  they differed before (fix1: a backstop to `variable_declarations_differ`). Otherwise it is a defect
  (`command_crashed`), and nothing is written.
- **Writing** (#464 W1). Each file is first written beside itself as `<file>.part`; then every file is read again, and
  only when each is still the bytes that were read is each part renamed over its file. A file changed meanwhile, by
  another writer (the adoption of a standard pack writes `schedule.json` too), or no longer readable, is `file_changed`
  (exit 5): the parts this run wrote are removed again and nothing is written. A part that cannot be written or renamed
  is `export_write_failed`; the files renamed before it stay written, and `apply` can run again.
  - **The part's name** is the file's own name with `.part` added, in the same folder, so the rename stays on one volume:
    `schedule.json.part` beside `schedule.json`, `<pack file>.json.part` beside a pack file, `control.json.part` in the
    pack's folder. It is the same name on every run (no process id).
  - **A part that is already there** (#466 V-a; for every write of `apply`, the values' and the valuations' too). Before
    it writes anything, `apply` looks beside each file it would write: a `<file>.part` there (a file, a folder or a
    link) was left by another write, an `apply` killed before it renamed or removed its part, or an interrupted adoption
    of a standard pack, whose `schedule.json.part` the Runtime's `actinglab` trusts to finish that adoption (its
    `contracts/standard-pack-authoring.md`, "If a call was interrupted"). It is `part_file_present` (exit 5, `path` the
    file, `part` the part; `check` reports it too, for each file with a difference `apply` writes), the whole `apply` is
    refused, and nothing is written, written over or removed: a person looks at it, finishes or undoes what left it, and
    moves it out of the checkout. Each part is created exclusively, so one that appears after `apply` looked is refused
    the same way, a file or a folder alike (and the parts this run wrote before it are removed again): Windows refuses
    the creation over a folder as a permission, not as a file that exists, so when a creation fails the tool looks
    again, and what is there then is `part_file_present`, never `export_write_failed` (fix1). It is an error of kind (a)
    ("Errors and warnings"): a place the writer itself is to write is not clean. Its exit status is `file_changed`'s
    (5), which says the same of the file itself.
  - **A part can be left behind.** A process killed after it wrote a part and before it renamed it (or removed it again)
    leaves the part where it was. Nothing reads it, the next `check` and `apply` report it (`part_file_present`), and
    nothing removes it: a person does. A repository that does not ignore `*.part` shows it in `git status`; it must not
    be committed (a pack's folder is the pack's content, every file of it).
  - **What a failure removes**: only the parts this run created, those of the files it was about to write (one it
    created and could not write too), never another file; a file another writer changed keeps that writer's bytes, and
    a part another write left stays as it is.
- **`data`** holds `path`, `model_id`, `state`, `repo`, and:
  - `changed`: each with `entry`, `threshold`, `file`, [`rule_id` or `pool_id`], `path`, `from` and `to`; a value
    binding's (#464 W1) with `entry`, `value`, `file`, `rule_id`, `path`, `from` (null when inserted), `to`, `ratio` (`to`
    over `from` as an exact rational, null without a `from` or when it is 0), `ratio_flagged` (the ratio is below 1/2 or
    above 2: a change to show before it is merged), `origin` (`{from, to}`, `from` null when absent) and `inserted` (the
    members inserted, in order, `limited` among them, #466 W3); a valuation binding's (#466 W3) with `entry`,
    `valuation`, `file`, `pool_id`, `path`, `round`, `from`, `to` (W), `ratio` (null when `from` is 0), `ratio_flagged`,
    `origin`, `inserted` (`valuation_origin` when inserted), `scale` (Q, as read) and `precision` (null within the bound,
    else `{error, bound, suggested_scale}`: a W written with `precision_low`); a default binding's (#466 V-a), one per
    declaration it writes, with `entry`, `threshold`, `variable`, `file` (the control.json as bindings.json would name
    it), `pointer` (the declaration's default), `from`, `to`, `ratio` (null when `from` is 0), `ratio_flagged`, `origin`
    (`{from, to}`) and `inserted` (`default_origin` when inserted);
  - `written`: the files whose bytes changed.

### Stop lines and hard lines

A pool of `schedule.json` may write two water lines (#424 RL-M1; the Runtime's SS-2h, its scheduling contract's
"Pool lines"): `stop_line`, where spending at the cap stops, above `hard_line`, which the scheduler never spends
below. Each is a fact reference to the pool's capacity fact with a negative offset (the read cap less a margin), or a
constant, the line itself. The model writes them by this convention:
- **Rules:** two `derive` rules of the resource, `stop_line.<x>` and `hard_line.<x>`, `<x>` the resource's short
  name. The value of `stop_line.<x>` is the offset from the cap (minus the margin); that of `hard_line.<x>` is the
  stop line's offset less one run of the costliest task that consumes the pool. A constant line is the line itself.
- **Exports:** the `constant` thresholds `thr.stop_line.<x>` and `thr.hard_line.<x>` of `exports.json`. An offset
  that reads no account state passes `per_account` (see "The values").
- **Bindings:** by `pool_id`, at `/stop_line/offset` and `/hard_line/offset` (a fact reference), or at `/stop_line`
  and `/hard_line` (a constant). Either takes a `constant` threshold (see "Where a literal may sit").

It is a convention only: the tool checks no name, sign or order of the lines. That a pool writes both or neither, the
stop line above the hard line, and neither above the cap are the Runtime's checks. `--strict` scans the lines as
quantities of the pool, as it does the capacity.

## The search

The generic search (`src/acmodel/core/search.py`; #424 design 4.6, design-py 4.6) fills teams from a roster of
entities, with an engine through the engine host (see "Engines" below). No command runs it yet: a command builds
its problem and calls it. Its configuration keys are under `search` (`contracts/cli.md`).

### The problem

- **Entities:** opaque ids, each with tags, which only the legality rules read, and data (a JSON object), which
  only the engine reads.
- **Teams**, in order, each with a `context` (a JSON object for the engine), and:
  - **slots**, in order: a slot takes `count` distinct entities, each with every tag of its `requires` and none of
    its `excludes`;
  - **quotas:** at least `low` and at most `high` (if given) of the team's members have the quota's tag.
- **Disjoint:** an entity is a member of at most one team.
- **The metric:** the `evaluate` metric to maximise. A team's value is that metric of its members, exact (the exact
  value of the number, never rounded); an assignment's value is the sum of its teams' values.

A team's **row** is its members slot by slot, each slot's members in id order. A problem is built by the core, so a
malformed one is a defect of the tool, not an input.

### What the search asks the engine

| Op | Requests | Result |
|---|---|---|
| `predict` (optional) | one per team: `team`, `context`, `slots` (each `slot`, `count`, and `eligible`: the ids that may fill it) and `entities` (every eligible entity) | `additive` (every entity of the request to a number), `pairwise` (optional: an id to an object of later ids, in id order, to a number; an absent pair is 0) and `depends_on`, and nothing else |
| `evaluate` | one per team row: `team`, `context`, `slots` (each `slot` and its `members`) and `entities` (the members) | an `evaluate` result whose `metrics` hold the metric |

Another predict result, or an evaluate result without the metric, is `engine_protocol_error` (`result_invalid`, op
`predict` or `evaluate`, `request` its index in the call), with `ref` the pointer of the problem. The engine host's
errors pass through. Any of them ends the search.

### Steps

1. **Screen.** Every legal row of each team is enumerated with numpy: the product of the slots' combinations, in
   chunks of `search.screen_chunk_rows` rows, less the rows that repeat an entity or break a quota. Each row is
   scored with the predict terms, each rounded half to even at `search.screen_scale` to a 64-bit integer: the sum of
   its members' additive terms and of its pairs' pairwise terms. The screen only decides which rows are evaluated
   first; every value shown comes from `evaluate`.
2. **Proof mode** (`method` `exact`). When all teams have at most `search.exact_max` legal rows together, every row
   is evaluated, and the best assignment is proven (`proven: true`).
3. **Otherwise** (`method` `heuristic`, `proven: false`; the engine must have `predict`):
   - the first `search.top_k` rows of each team by screen score are evaluated;
   - the best assignment of the evaluated rows is taken. The rows that its local swaps give (a member replaced by an
     entity no team uses; two members of two slots, or of two teams, exchanged) and that are legal and not evaluated
     yet are evaluated, and the best assignment is taken again, until its swaps give no new row;
   - while the evaluated rows hold no assignment of all the teams, the next `search.top_k` rows of each team are
     evaluated.

The **best assignment** of one team is its best evaluated row; of two or more, a depth-first search over their
evaluated rows, best first, bounded by the best values of the teams left.

**Ties** break by id, then index. Of two rows or assignments of equal value, the first is the one whose members,
team by team and each team's in id order, come first in id order (ids compare by code point: `a10` before `a9`);
then the one whose members, slot by slot, come first. The screen orders equal scores the same way. So no result
depends on the enumeration, the chunks or the number of workers.

**Budget.** `search.node_limit` bounds the team rows one search evaluates, and the nodes of each assignment of two
or more teams; never a time. A search that reaches it ends with the best assignment it found, `proven: false`, and
the warning `search_budget_exhausted` (`solve` `search`, `phase` `evaluate` or `assign`).

### Warm start

A search leaves a state: the roster, the rounded predict terms, and every screened row with its scores. A later
search of the same teams (the same slots and quotas, and the same `search.screen_scale`), given that state, screens
only the rows that hold an entity that is new or gone, or whose tags or terms changed; a changed pairwise term
changes both its entities. The other rows keep their scores. Its result is the cold search's: the same rows with the
same scores, evaluated alike. `start` is `warm`, and `work.screened` counts only the rows it screened.

### The approximation loss

The additive pick is what the additive terms alone would choose: each team in order takes its legal row with the
largest sum of additive terms among the entities the earlier teams left (ties as above). Its rows are evaluated
first. The loss is the best value less the pick's value, and `relative` is the loss over the best value, when that
is above 0. The loss is `exact` when the search is proven; otherwise the optimum may be higher, and the loss is a
lower bound.

### Output

- `method`, `proven`, `start` (`cold` or `warm`);
- `value`: the best assignment's value;
- `teams`: for each team, `team`, `slots` (each `slot` and its `members`) and `value`;
- `space`: the legal rows of all teams;
- `approximation`: null when the engine has no `predict`. Otherwise `additive` (as `teams`; a team's `value` is null
  when the budget left it unevaluated), `value`, `loss`, `relative` and `exact`; all but `exact` are null when the
  additive pick cannot fill every team;
- `work`: `screened` (the rows this search screened) and `evaluated` (the team rows it evaluated).

A value is a string holding an exact rational.

### Failures

`search_failed` (exit 1), by `reason`:
- `no_legal_assignment`: a team has no legal row (`team`), or the disjoint teams have no assignment that fills them
  all;
- `op_missing`: the engine has no `evaluate`, or no `predict` while the legal rows (`space`) are more than
  `search.exact_max`;
- `space_too_large`: the product of a team's slot combinations has more rows (`rows`) than `search.screen_max_rows`;
  nothing is enumerated;
- `screen_overflow`: a team's rounded predict terms could sum beyond the 64-bit integers of the screen;
- `budget_exhausted`: `search.node_limit` was reached (`phase`) before any assignment of all the teams was evaluated.

## Engines: `engine.json` and the interface `acmodel.engine.v2`

An engine is Python code in an engine's home outside this repository: an adapter, and the calculator code
and data it uses (#424 design-py section 7). `engines.roots` of the local configuration says where each home
is. The engine host (`src/acmodel/engine/`, `cli.md` "Engine host") runs engines only in its own worker
processes.

### `engine.json` (`acmodel.engine.v2`)

It sits in the home and is read strictly, as the files above are (`detail.format` is `acmodel.engine.v2`).

| Member | Value |
|---|---|
| `schema_version` | `acmodel.engine.v2` |
| `engine_id` | an id: the one `model.json` and `engines.roots` name |
| `version` | digits separated by dots |
| `python` | the Python minor version it runs on; another than the running one (`3.13`) is refused |
| `entry` | `module:callable`, the function the worker calls: `make_engine(config, scratch_dir)` |
| `sys_path` | folders of the home that the worker puts first on `sys.path` (`.` is the home); each must exist |
| `code` | glob patterns (`*`, `?`, `**`) of the engine's Python files; at least one |
| `data` | glob patterns of the other files the engine reads |
| `external` | `{source, sha256}` datasets, verified as a data file's are (`data_external_missing`, `data_external_hash_mismatch`); their local paths reach `make_engine` |
| `ops` | from `describe`, `evaluate`, `predict`, `search`: `describe` among them, none twice |
| `deterministic` | `true` |
| `max_batch` | the most requests per `evaluate` or `predict` call; at least 1 |
| `memory_mib_estimate` | the expected memory of one worker, in MiB, for the planned-memory report |
| `config` (optional) | any JSON value, for the adapter |
| `note` (optional) | text |

- **Paths and patterns** are relative to the home, with `/`, and have no `.` or `..` segment. Every pattern
  must match at least one file.
- **The listed files** are those that `code` or `data` match. They are everything under the home the
  engine may read (besides `engine.json`), and every module of the engine must be one of the `code` files.
- **The fingerprint** is the sha256 over canonical JSON of: the sha256 of `engine.json`'s bytes; every listed
  file as [path, sha256 of its bytes], sorted by path; the external datasets as [source, sha256]; and the
  library versions (the Python minor version, numpy, scipy). The tool computes it; `engine.json` never
  supplies it. Any changed byte of a listed file, of `engine.json` or of a library version is a new
  fingerprint, so every cached result of the engine is computed again.

### The interface

```text
make_engine(config, scratch_dir) -> engine     config: {"root", "manifest", "external"}
engine.describe() -> {engine_id, version, ops, metrics, entity_classes, max_batch}
engine.evaluate(requests) -> [result, ...]     one per request, in order
engine.predict(requests) -> [result, ...]      one per request, in order
engine.search(request) -> result
engine.reset() -> None                         drops derived caches, never prepared inputs
```

- **Values.** Requests and results are JSON values only: dict with string keys, list, str, int, finite
  float, bool and None, exactly those types. A tuple, a set, a subclass or NaN in a result is
  `engine_protocol_error` (`not_json`), with `ref` the pointer of the value in that request's result.
- **A request** is an object. Its member `entities`, if present, maps opaque entity ids to what the engine
  may read about each; every other member is read whole.
- **A result** holds `depends_on`, the ids of the request's `entities` that the result read, each once. An
  `evaluate` result also holds `metrics` (metric name to number) and optionally `flags`, `unmodelled` and
  `pending_readings_used` (lists of strings), and nothing else. A `predict` or `search` result's other
  members are the engine's. A result of another shape is `engine_protocol_error` (`result_invalid`).
- **A domain failure** of one request is the result `{"error": {"code": <string>, "detail": <JSON value>}}`:
  that request's `engine_failed` (`adapter_error`), with `engine_code` the code and `engine_detail` the
  detail as canonical JSON.
- **`describe`** agrees with `engine.json` on `engine_id`, `version`, `max_batch` and the set of `ops`;
  `metrics` and `entity_classes` are lists of strings. Otherwise `engine_protocol_error`
  (`describe_invalid`).
- **What an engine must not do** is in `cli.md` ("Engine host", Guards): write outside its scratch
  directory, read unlisted files or modules of its home, or change `sys.argv`, the working directory,
  `sys.path` or `os.environ`.
