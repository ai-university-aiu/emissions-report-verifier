<h1 align="center">Emissions Report Verifier</h1>

<p align="center">Founder: D. R. Dison (https://www.linkedin.com/in/d-r-dison)</p>

<p align="center">
  <img src="https://img.shields.io/badge/license-Apache--2.0-blue?style=for-the-badge" alt="license Apache--2.0">
  <img src="https://img.shields.io/badge/language-Rust-orange?style=for-the-badge" alt="language Rust">
  <img src="https://img.shields.io/badge/version-0.1.0-blue?style=for-the-badge" alt="version 0.1.0">
</p>

<p align="center"><strong>Recomputes the arithmetic inside a stated machine learning energy and carbon claim and lists the provenance it fails to state.</strong></p>

---

## What it does

`emissions_report_verifier` reads one claim file and:

- checks **emissions = energy x grid carbon intensity** (with data centre overhead where the claim puts it),
- checks that **component energies add up** to the total, and that **power x time** matches the energy,
- checks the claim against a BoAmps measure, a time window, and optionally **tracker CSV rows**,
- requires the **method, hardware, intensity source and time window** to be stated,
- flags intensity values **you** list (for example a tracker's fallback value), each with its source.

It does **not** measure power, estimate emissions, or judge a method. A consistent claim can still be wrong. It ships **no emission factor or intensity value**.

## Use

```
cargo build --release
target/release/emissions_report_verifier check --claim examples/claim_mismatch.json --output_format text
target/release/emissions_report_verifier check --claim claim.json --tolerance_percent 2
target/release/emissions_report_verifier check --claim claim.json --required_fields fields.json --report_file findings.json
target/release/emissions_report_verifier check --claim claim.json --tracker_csv emissions.csv
target/release/emissions_report_verifier validate --required_fields fields.json
```

```
mismatch emissions_equals_energy_times_intensity: stated 20 kgCO2eq, computed 50 kgCO2eq, difference 60.00 percent
```

All numbers in `examples/` are invented.

| Exit code | Meaning |
|---|---|
| 0 | no required field missing and no mismatch |
| 1 | a required field is missing or a check mismatched |
| 2 | configuration or schema error (wrong unit, unknown key, repeated key) |
| 3 | unreadable input (missing, too large, not JSON or CSV) |
| 4 | internal error |

## The claim file

JSON. The sections `header`, `task`, `measures`, `system`, `software`, `infrastructure`, `environment`, `quality` follow [BoAmps](https://github.com/Boavizta/BoAmps) field names, and a `claim` block states the results. Every quantity in `claim` carries a unit:

```json
{"claim": {
  "total_energy": {"value": 100, "unit": "kWh"},
  "emissions": {"value": 50, "unit": "kgCO2eq"},
  "carbon_intensity": {"value": 0.5, "unit": "kgCO2eq/kWh", "source": "who published it"},
  "method": "how energy was obtained",
  "hardware": "what ran the job",
  "time_window": {"start": "2026-03-01 00:00:00", "end": "2026-03-03 00:00:00"}
}}
```

Schemas are in [schemas/](schemas/). A tracker CSV uses the column names CodeCarbon writes: `energy_consumed` (kWh) and `emissions` (kg CO2eq), and every row is counted.

## Compatibility

| Location | Build feature | Read | Write | Real cloud |
|---|---|---|---|---|
| local path | none (default) | tested | tested | not applicable |
| `s3://` | `amazon_web_services` | tested on the moto emulator | tested on the moto emulator | untested |
| `gs://` | `google_cloud` | tested on fake-gcs-server | untested | untested |
| `abfss://` | `microsoft_azure` | tested on Azurite (blob endpoint) | tested on Azurite (blob endpoint) | untested |

Only one Linux machine was used. macOS and Windows are untested.

`STORAGE_EMULATOR_HOST` is for local test emulators only: when set, the Google adapter skips the credential search and allows plain http.

## Status

Version 0.1.0 is built. `cargo test` ran 27 tests and `EMULATOR_TESTS=1 cargo test --all-features` ran 32, all passing. There is no web service and no client library for other languages.

## Documents

| Document | What it holds |
|---|---|
| [Definition](docs/1_Definition_v1.txt) | what it is, what it is not, and the prior-art record |
| [Specification](docs/2_Specification_v2.txt) | requirements |
| [Pseudocode](docs/3_Pseudocode_v2.txt) | algorithms in English Readable Code |
| [Architecture](docs/4_Architecture_v1.txt) | design |
| [Refinement](docs/5_Refinement_v3.txt) | test plan and lessons |
| [Completion](docs/6_Completion_v2.txt) | honest status |
| [Demonstration](docs/7_Demonstration_v2.txt) | walkthrough |
| [Paper](paper/emissions_report_verifier_paper_v1.txt) | the announcing paper |

The rules of this repository are in [CONSTITUTION.md](CONSTITUTION.md).

## License

Apache-2.0. See [LICENSE](LICENSE).

---

<p align="center">Part of the <strong>AIU</strong> (Artificial Intelligence University) family of open standards and tools.</p>
