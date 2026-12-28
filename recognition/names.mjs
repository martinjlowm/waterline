/** Words that follow a genus in the watering data without naming a species. */
const NOT_A_SPECIES =
  /^(spp?|species|hybrids?|cultivars?|varieties|types?|and|or|with|from|the|many|various|some|in)$/;

/** Capitalised words that start a clause in the watering data and are not a genus. */
const NOT_A_GENUS =
  /^(Asiatic|Bromeliads|Darwin|Floribunda|Grandiflora|Indian|June|Kurume|Lacinato|Orchids|Oriental|Red|Various|Violas|Wheatgrass)$/;

/** Splits on commas and semicolons that are outside parentheses. */
function clauses(text) {
  return text.split(/[,;](?![^(]*\))/).map((clause) => clause.trim());
}

const isCultivar = (clause) => / '/.test(clause);

/** The first common name in the parentheses. A cultivar's own name does not fit its species. */
function commonName(clause) {
  if (isCultivar(clause)) return undefined;
  const listed = clause.match(/\(([^)]*)\)/)?.[1] ?? '';
  return listed
    .split(/[,;]/)
    .map((name) => name.trim())
    .find((name) => /^[A-Z]/.test(name));
}

/** The former scientific name that a clause gives as `syn. Sansevieria trifasciata`. */
function synonym(clause, genera) {
  const named = clause.match(/\bsyn\. ([A-Z][a-z]*)(\.?) ([a-z][a-z-]+)/);
  if (!named) return undefined;
  const [, word, abbreviated, epithet] = named;
  const genus = abbreviated ? genera.get(word[0]) : word;
  return genus && `${genus} ${epithet}`;
}

/**
 * How badly an entry fits a plant that one of its clauses names. The first difference decides:
 * sprouts, plants that live outdoors, a cultivar, then an entry for many plants at once.
 */
function misfit({ category, commonExamples }, clause) {
  return [
    category.startsWith('Sprouts'),
    !category.startsWith('Houseplants'),
    isCultivar(clause),
    commonExamples.split(',').length,
  ].map(Number);
}

function byMisfit(a, b) {
  const differs = a.misfit.findIndex((value, i) => value !== b.misfit[i]);
  return differs < 0 ? 0 : a.misfit[differs] - b.misfit[differs];
}

/**
 * Every plant that an entry of the watering data names, as a species or as a bare genus.
 *
 * `Hoya carnosa (Wax plant), H. kerrii` gives `Hoya carnosa` and `Hoya kerrii`.
 */
function plantNames(entry) {
  const genera = new Map();
  return clauses(entry.commonExamples).flatMap((clause) => {
    const named = clause.match(/^(?:[x×]\s*)?([A-Z][a-z]*)(\.?)(?:\s+[x×])?(?:\s+([a-z][a-z-]+))?/);
    if (!named) return [];
    const [, word, abbreviated, epithet] = named;
    if (NOT_A_GENUS.test(word)) return [];
    if (!abbreviated) genera.set(word[0], word);
    const genus = abbreviated ? genera.get(word[0]) : word;
    if (!genus) return [];
    const isSpecies = epithet && !NOT_A_SPECIES.test(epithet);
    return {
      species: isSpecies ? `${genus} ${epithet}` : genus,
      commonName: commonName(clause),
      synonym: synonym(clause, genera),
      careId: entry.id,
      misfit: misfit(entry, clause),
    };
  });
}

/**
 * The names to compare a photo with, each with the entry that says how to water the plant.
 *
 * The model learned some plants under a former name, so a synonym is a row of its own that
 * reports the current species.
 */
export function comparedNames(entries) {
  const plants = new Map();
  for (const named of entries.flatMap(plantNames).toSorted(byMisfit)) {
    const { species, commonName, careId, synonym } = named;
    const known = plants.get(species) ?? { careId, synonyms: new Set() };
    known.commonName ??= commonName;
    if (synonym) known.synonyms.add(synonym);
    plants.set(species, known);
  }
  return [...plants].flatMap(([species, { careId, commonName = species, synonyms }]) =>
    [species, ...synonyms].map((comparedAs) => ({ species, commonName, careId, comparedAs })),
  );
}
