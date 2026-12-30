# acmg-curator

A desktop application for curating genetic variants and classifying them with
the ACMG/AMP criteria. It handles sequence variants, copy number variants and
repeat expansions, and stores the results, with the evidence and the curator's
reasoning, in a single JSON file.

The app is built with [Tauri v2](https://tauri.app) (Rust) and Angular.

> **Research tool.** acmg-curator records and adds up a curator's judgements. It
> does not replace them, has not been validated for clinical use, and should not
> be the basis of a diagnosis or a clinical report on its own.

## What it does

| Variant type | Entered as | Classified with |
|---|---|---|
| Sequence variant | gene, transcript, HGVS `c.` or `n.` | ACMG/AMP criteria, added up as points (Tavtigian) |
| Copy number variant | gene, deletion or duplication, optional GRCh38 coordinates | ClinGen CNV scoring (Riggs et al. 2020) |
| Repeat expansion | gene, transcript, e.g. `c.*224CTG[1000]` | size ranges for each gene and disease |

Each variant can be curated for one or more diseases. Every criterion can carry
a comment and PMIDs, and the curator's ORCID and the date are recorded.

## Installation

Download the installer for your system from the
[latest release](https://github.com/P2GX/acmg-curator/releases/latest):
`.dmg` for macOS (Apple silicon), `.exe` for Windows, `.deb` or `.rpm` for Linux.

The macOS app is signed and notarized. The Windows installer is not signed: in the
SmartScreen window, choose **More info** → **Run anyway**.

To run from source instead, you need [Node.js](https://nodejs.org), Rust and the
[Tauri prerequisites](https://tauri.app/start/prerequisites/) for your system.

```bash
git clone https://github.com/P2GX/acmg-curator.git
cd acmg-curator
npm install
npm run tauri dev
```

## Curating a variant

1. **Set your ORCID** with the button at the top.
2. **Open** an existing curation file, or start a new one.
3. **Look up the gene.** The HGNC ID and the MANE Select transcript are filled in.
4. **Add the variant.** Sequence variants are validated before they are added,
   and repeat expansions are checked against the NCBI transcript.
5. **Add a disease**, by typing it, pasting a phenotype row from OMIM, or
   choosing one you have used before.
6. **Go through the criteria** and add comments and PMIDs.
7. **Save.** The app does not save automatically, but warns you before closing
   with unsaved changes.

Typing a gene symbol limits the variant lists to that gene.

### Sequence variants

The criteria are presented group by group, each with an explanation, sources and
cautions about common mistakes. **Fetch evidence** looks up the variant in
gnomAD, REVEL (through MyVariant.info) and ClinVar. Some criteria then receive a
suggestion, which you accept or ignore; nothing is applied on its own.

Criteria that are met count as supporting (1 point), moderate (2), strong (4) or
very strong (8). Benign criteria count negatively.

| Points | Classification |
|---|---|
| 10 or more | Pathogenic |
| 6 to 9 | Likely pathogenic |
| 0 to 5 | Uncertain significance |
| -1 to -6 | Likely benign |
| -7 or less | Benign |

BA1 alone makes a variant benign. The app warns about criteria that count the
same evidence twice or contradict each other, but leaves the decision to you.

**Frequency thresholds** for BA1, BS1 and PM2 depend on the gene and disease.
Enter those of an expert panel, or let the app estimate them from the
inheritance, prevalence, penetrance and allelic heterogeneity of the disease.

**Expert panel specifications** can be imported from the
[ClinGen Criteria Specification Registry](https://cspec.genome.network/cspec/ui/svi/).
Check the imported thresholds before using them.

### Copy number variants

The app shows ClinGen dosage sensitivity curations for the gene and for
overlapping regions, and adds up the points of the ClinGen CNV standard. If the
publication does not give breakpoints, you can record which recurrent region you
assume, and why.

### Repeat expansions

Enter the upper limit of the normal and premutation ranges and the lowest fully
penetrant size, with their source. The verdict (normal, premutation, reduced
penetrance or pathogenic) follows from the repeat count. A count range that
spans two categories is reported as such.

### Gene-disease validity

Looking up a gene shows ClinGen's gene-disease validity assertions. Only those
you confirm are stored, with the date of retrieval.

## Results

**Results table** lists one row for each variant and disease: gene, transcript,
variant, type, criteria, assessment, ClinVar classification, disease,
gene-disease validity, PMIDs, comments and more. **Export TSV** writes the rows
shown.

- `n/a` under ClinVar means that no record was found, or that the variant is a
  CNV or repeat expansion. `not looked up` means that evidence was not fetched.
- ClinGen identifies diseases with MONDO. If a curation uses another ID, such as
  OMIM, all stored assertions of the gene are listed; check which one applies.

### Variants that are set aside

Tick **Curation finished** when a curation is complete. Finished curations that
are not pathogenic or likely pathogenic (for repeats, also not reduced
penetrance) are listed under **Not P/LP and rejected**, as are curations for
which you give a reason for rejecting. Variants you drop without curating them,
for example because the published description cannot be interpreted, go into
the rejected log with their reason.

## The curation file

The JSON file holds the genes, variants, curations, frequency thresholds, repeat
size ranges and imported specifications. Verdicts are recalculated from the
criteria when a file is opened, so editing a verdict by hand has no effect.

The app reopens the curation file used last. Its location is kept in
`.acmg-curator/settings.json` in your home folder.

## Online services

The app needs a network connection for lookups. It sends gene symbols,
transcripts and variant descriptions to these services, and no patient data:

| Service | Used for |
|---|---|
| [HGNC](https://www.genenames.org) | gene identifiers and MANE Select transcript |
| [VariantValidator](https://variantvalidator.org) | validation of sequence variants |
| [gnomAD](https://gnomad.broadinstitute.org) | population frequencies |
| [MyVariant.info](https://myvariant.info) | REVEL scores |
| [NCBI](https://www.ncbi.nlm.nih.gov) | ClinVar records and transcript sequences |
| [ClinGen](https://clinicalgenome.org) | dosage sensitivity, gene-disease validity, panel specifications |

Comments are not sent anywhere. Do not enter information that identifies a
patient in them if you intend to share the file.

## Development

```bash
npm run build                                       # build the user interface
cargo test --manifest-path src-tauri/Cargo.toml     # unit tests
cargo test --manifest-path src-tauri/Cargo.toml -- --ignored   # tests that use the online services
```

## Releasing

With everything committed:

```bash
npm version patch
git push --follow-tags
```

This raises the version number and pushes a tag. GitHub Actions then builds the
installers and publishes the release once all of them have been built. If a build
fails, the release stays a draft.

## Problems and suggestions

Please [open an issue](https://github.com/P2GX/acmg-curator/issues).

## License

[MIT](LICENSE)
