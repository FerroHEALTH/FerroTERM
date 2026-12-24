// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

// The code systems the home page lists: a group, its words, and the rows of the book's table
// (website/book/src/evaluate/code-systems.md) those words stand for. scripts/checks/code-systems.sh
// fails when a row of the table is named here by no group.
// code-systems:begin
export const groups = [
  {
    group: 'Clinical',
    words: 'SNOMED CT with its Global Patient Set, LOINC, ICPC-2, ICF, ORPHAcodes and NPU.',
    rows: ['SNOMED CT', 'SNOMED CT Global Patient Set', 'LOINC', 'ICPC-2', 'ICF (standalone)', 'ORPHAcodes', 'NPU'],
  },
  {
    group: 'Diseases',
    words: 'ICD-10 (WHO), ICD-10-NL, ICD-10-CM, ICD-11 MMS, ICD-11 ICF, ICD-11 Foundation and ICD-O-3.',
    rows: ['ICD-10 (WHO)', 'ICD-10-NL', 'ICD-10-CM', 'ICD-11 MMS', 'ICD-11 ICF', 'ICD-11 Foundation', 'ICD-O-3'],
  },
  {
    group: 'Medicines and devices',
    words: 'RxNorm, ATC/DDD, G-Standaard, EDQM Standard Terms, EMA SPOR, EMDN and UDI device identifiers.',
    rows: ['RxNorm', 'ATC/DDD', 'G-Standaard', 'EDQM Standard Terms', 'EMA SPOR', 'EMDN', 'UDI device identifiers'],
  },
  {
    group: 'Dutch',
    words:
      'DHD Diagnosethesaurus and Verrichtingenthesaurus, Nederlandse Labcodeset, and the NHG map from ICPC-1 to SNOMED CT.',
    rows: [
      'DHD Diagnosethesaurus and Verrichtingenthesaurus',
      'Nederlandse Labcodeset',
      'NHG ICPC-1 to SNOMED CT map',
    ],
  },
  {
    group: 'Research and imaging',
    words: 'OMOP Standardized Vocabularies and the DICOM Controlled Terminology.',
    rows: ['OMOP Standardized Vocabularies', 'DICOM Controlled Terminology (DCM)'],
  },
  {
    group: 'General',
    words: 'UCUM, BCP 47, BCP 13, ISO 3166-1, ISCO-08 and the EHDS identifier types.',
    rows: ['UCUM', 'BCP 47', 'BCP 13', 'ISO 3166-1', 'ISCO-08', 'EHDS identifier types'],
  },
  {
    group: 'Any other',
    words: 'Every FHIR CodeSystem, ValueSet and ConceptMap.',
    rows: ['FHIR CodeSystem, ValueSet, and ConceptMap resources'],
  },
];
// code-systems:end
