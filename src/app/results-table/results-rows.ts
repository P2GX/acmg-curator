/** One row of the results table for each variant and disease. */
import type {
  CopyNumberVariant, CuratedVariant, Curation, Gene, RejectedEntry, RepeatVariant, ValidityAssertion
} from '../models/curation';

/** 'finished' curations are P or LP (for repeats also reduced penetrance) */
export type RowStatus = 'finished' | 'in progress' | 'not P/LP' | 'rejected';

export interface ResultRow {
  status: RowStatus;
  reason: string;
  gene: string;
  hgncId: string;
  transcript: string;
  variant: string;
  protein: string;
  genomic: string;
  type: string;
  criteria: string;
  assessment: string;
  points: string;
  /** ClinVar variation ID; empty if ClinVar has no record or was not asked */
  clinvarId: string;
  clinvar: string;
  disease: string;
  validity: string;
  pmids: string;
  comment: string;
  curator: string;
  date: string;
}

const SHORT: Record<string, string> = {
  'Pathogenic': 'P',
  'Likely pathogenic': 'LP',
  'Uncertain significance': 'VUS',
  'Likely benign': 'LB',
  'Benign': 'B'
};

const PREFIXES = ['PVS', 'PS', 'PM', 'PP', 'BA', 'BS', 'BP'];
const DEFAULT_STRENGTH = ['veryStrong', 'strong', 'moderate', 'supporting', 'standAlone', 'strong', 'supporting'];
const SUFFIX: Record<string, string> = {
  supporting: 'Supporting', moderate: 'Moderate', strong: 'Strong', veryStrong: 'VeryStrong', standAlone: 'StandAlone'
};

const prefixIndex = (code: string) => PREFIXES.indexOf(code.replace(/\d+$/, ''));
const byCode = (a: string, b: string) =>
  prefixIndex(a) - prefixIndex(b) || a.localeCompare(b, undefined, { numeric: true });

const ACCEPTED = ['P', 'LP', 'Reduced penetrance'];

export function rowStatus(finished: boolean, rejection: string, assessment: string): RowStatus {
  if (rejection.trim()) return 'rejected';
  if (!finished) return 'in progress';
  return ACCEPTED.includes(assessment) ? 'finished' : 'not P/LP';
}

/** Rows that belong in the Not P/LP and rejected section */
export const isSetAside = (row: ResultRow) => row.status === 'not P/LP' || row.status === 'rejected';

/** Criteria that are met; the strength is named only where it was changed, e.g. PM2_Supporting */
export function metCriteria(criteria: Curation['criteria']): string {
  return Object.keys(criteria).sort(byCode).flatMap(code => {
    const status = criteria[code].status;
    if (typeof status !== 'object') return [];
    return [status.met === DEFAULT_STRENGTH[prefixIndex(code)] ? code : `${code}_${SUFFIX[status.met]}`];
  }).join(';');
}

/**
 * The stored assertion for the curation's disease. Curations mostly use OMIM and
 * ClinGen uses MONDO, so without a matching ID all of the gene's assertions are named.
 */
export function validityText(assertions: ValidityAssertion[], diseaseId: string): string {
  const same = assertions.filter(a => a.diseaseId === diseaseId);
  return (same.length ? same : assertions)
    .map(a => `${a.classification} (${a.diseaseLabel}, ${a.moi})`)
    .join('; ');
}

function clinvarText(entry: CuratedVariant): string {
  const records = entry.evidence?.clinvar;
  if (!records) return 'not looked up';
  if (!records.length) return 'n/a';
  return records.map(r => `${r.classification || 'no classification'} (${r.reviewStatus})`).join('; ');
}

function clinvarIds(entry: CuratedVariant): string {
  return (entry.evidence?.clinvar ?? []).map(r => r.id).join(';');
}

interface AnyCuration {
  diseaseId: string;
  diseaseLabel: string;
  finished?: boolean;
  rejection?: string;
  comment?: string;
  curatorOrcid?: string;
  date?: string;
}

type Variant = Omit<ResultRow,
  'status' | 'reason' | 'criteria' | 'assessment' | 'points' | 'disease' | 'validity' | 'pmids' | 'comment' | 'curator' | 'date'>;
type Result = Pick<ResultRow, 'criteria' | 'assessment' | 'points'> & { pmids: string[] };

/** A variant without a curation still gets a row */
function expand<C extends AnyCuration>(
  variant: Variant, curations: C[], gene: Gene | undefined, result: (curation: C) => Result
): ResultRow[] {
  const assertions = gene?.validityAssertions ?? [];
  if (!curations.length) {
    return [{
      ...variant, status: 'in progress', reason: '', criteria: '', assessment: 'not evaluated', points: '', disease: '',
      validity: validityText(assertions, ''), pmids: '', comment: '', curator: '', date: ''
    }];
  }
  return curations.map(curation => {
    const found = result(curation);
    return {
      ...variant,
      ...found,
      status: rowStatus(curation.finished ?? false, curation.rejection ?? '', found.assessment),
      reason: curation.rejection?.trim() ?? '',
      pmids: [...new Set(found.pmids)].join(';'),
      disease: `${curation.diseaseLabel} (${curation.diseaseId})`,
      validity: validityText(assertions, curation.diseaseId),
      comment: curation.comment ?? '',
      curator: curation.curatorOrcid ?? '',
      date: curation.date ?? ''
    };
  });
}

export function resultRows(
  genes: Record<string, Gene>,
  variants: CuratedVariant[],
  cnvs: CopyNumberVariant[],
  repeats: RepeatVariant[],
  rejected: RejectedEntry[] = []
): ResultRow[] {
  const small = variants.flatMap(entry => {
    const v = entry.variant;
    return expand({
      gene: v.symbol, hgncId: v.hgncId, transcript: v.transcript, variant: v.hgvs,
      protein: v.pHgvs ?? '', genomic: v.gHgvs, type: 'sequence', clinvarId: clinvarIds(entry), clinvar: clinvarText(entry)
    }, entry.curations, genes[v.symbol], c => ({
      criteria: metCriteria(c.criteria),
      assessment: c.verdict ? SHORT[c.verdict.classification] ?? c.verdict.classification : 'not evaluated',
      points: c.verdict ? String(c.verdict.points) : '',
      pmids: Object.values(c.criteria).flatMap(e => e.pmids ?? [])
    }));
  });
  const copyNumber = cnvs.flatMap(entry => {
    const v = entry.variant;
    const at = entry.coordinates;
    return expand({
      gene: v.geneSymbol, hgncId: v.hgncId, transcript: v.transcript, variant: v.label,
      protein: '', genomic: at ? `${at.chr}:${at.start}-${at.end}` : '',
      type: entry.kind === 'DEL' ? 'deletion (CNV)' : 'duplication (CNV)', clinvarId: entry.clinvarId ?? '', clinvar: 'n/a'
    }, entry.curations, genes[v.geneSymbol], c => ({
      criteria: Object.keys(c.evidence).sort(byCode)
        .map(code => `${code} (${c.evidence[code].points >= 0 ? '+' : ''}${c.evidence[code].points.toFixed(2)})`)
        .join(';'),
      assessment: c.verdict ? SHORT[c.verdict.classification] ?? c.verdict.classification : 'not evaluated',
      points: c.verdict ? c.verdict.points.toFixed(2) : '',
      pmids: Object.values(c.evidence).flatMap(e => e.pmids ?? [])
    }));
  });
  const expansions = repeats.flatMap(entry => expand({
    gene: entry.gene, hgncId: entry.hgncId, transcript: entry.transcript, variant: entry.hgvs,
    protein: '', genomic: '', type: 'repeat expansion', clinvarId: entry.clinvarId ?? '', clinvar: 'n/a'
  }, entry.curations, genes[entry.gene], c => ({
    criteria: '',
    assessment: c.verdict ? SHORT[c.verdict] ?? c.verdict : 'not evaluated',
    points: '',
    pmids: c.pmids ?? []
  })));
  // stable, so the order by position within each kind of variant is kept
  const logged: ResultRow[] = rejected.map(entry => ({
    status: 'rejected', reason: entry.reason, gene: entry.gene, hgncId: genes[entry.gene]?.hgncId ?? '',
    transcript: '', variant: entry.description, protein: '', genomic: '', type: 'not curated',
    criteria: '', assessment: '', points: '', clinvarId: '', clinvar: '', disease: '', validity: '',
    pmids: (entry.pmids ?? []).join(';'), comment: '', curator: entry.curatorOrcid ?? '', date: entry.date ?? ''
  }));
  return [...small, ...copyNumber, ...expansions, ...logged].sort((a, b) => a.gene.localeCompare(b.gene));
}

export const COLUMNS: { key: keyof ResultRow; title: string }[] = [
  { key: 'gene', title: 'Gene' },
  { key: 'status', title: 'Status' },
  { key: 'reason', title: 'Reason for rejecting' },
  { key: 'hgncId', title: 'HGNC ID' },
  { key: 'transcript', title: 'Transcript' },
  { key: 'variant', title: 'Variant' },
  { key: 'protein', title: 'Protein' },
  { key: 'genomic', title: 'Genomic (hg38)' },
  { key: 'type', title: 'Variant type' },
  { key: 'criteria', title: 'ACMG criteria' },
  { key: 'assessment', title: 'Assessment' },
  { key: 'points', title: 'Points' },
  { key: 'clinvarId', title: 'ClinVar variation ID' },
  { key: 'clinvar', title: 'ClinVar' },
  { key: 'disease', title: 'Disease' },
  { key: 'validity', title: 'Gene-disease validity' },
  { key: 'pmids', title: 'PMIDs' },
  { key: 'comment', title: 'Comment' },
  { key: 'curator', title: 'Curator' },
  { key: 'date', title: 'Date' }
];

/** The table as tab-separated text with a header line; tabs and line breaks in cells become spaces */
export function toTsv(rows: ResultRow[]): string {
  const clean = (text: string) => text.replace(/[\t\r\n]+/g, ' ');
  const lines = [
    COLUMNS.map(c => c.title),
    ...rows.map(row => COLUMNS.map(c => clean(row[c.key])))
  ];
  return lines.map(cells => cells.join('\t') + '\n').join('');
}
