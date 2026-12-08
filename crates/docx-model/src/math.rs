// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3,
// as published by the Free Software Foundation.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! The OMML math zone vocabulary (I-02 amendment, 22 Nov 2026, T27):
//! the typed tree of the minimum perimeter ratified at the T27
//! passo 0 (Q1) - text runs, fractions, superscripts, subscripts.
//! The rendering laws live in R-16 (`docs/regole/R-16-omml.md`);
//! the sub-layout is an engine box (I-08, T27b) and the emission
//! lands in T27c. The parser fills the tree; nothing here renders.

use crate::paragraph::Alignment;

/// One OMML math zone (I-02 amendment): the content of one
/// `m:oMath` element - inline in the host paragraph, which can mix
/// text and math (measured, R-16 L10). The `m:oMathPara` wrapper is
/// transparent (R-16 L9): each `m:oMath` child is its own zone.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MathZone {
    /// The in-perimeter constructs, in document order.
    pub nodes: Vec<MathNode>,
    /// The names of the out-of-perimeter constructs found inside
    /// the zone (`m:rad`, `m:d`, ... - R-16 Q1 perimeter),
    /// deduplicated, in first-encounter order. The parser records
    /// them and stays silent; the engine walk owns the honest
    /// `Feature::Math` reasons at the host paragraph, once per kind
    /// (pattern T21a).
    pub unsupported: Vec<String>,
    /// DOCX-NEW causa 17 (law L-DISPLAYJC): the display
    /// justification of an `m:oMathPara`-wrapped zone - `None` on a
    /// bare inline zone (the T29c graft law unchanged). The ECMA
    /// default of the wrapper's `m:jc` is CENTER (the L6-79 golden
    /// centers every display formula with nothing declared); the
    /// papers declare `m:jc="center"` explicitly on all 363 zones.
    pub display_jc: Option<Alignment>,
}

/// One construct of the minimum perimeter (R-16 Q1): the typed OMML
/// tree. Non-exhaustive like the other I-02 vocabularies - the G3
/// census decides whether the perimeter grows.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum MathNode {
    /// One text run (`m:r` with `m:t`): the literal text,
    /// Unicode-clean UTF-8, no normalization (I-02 principle 5).
    /// The R-16 L1 font map applies downstream (T27b), never here.
    TextRun(String),
    /// One text run whose `m:rPr` declares the double-struck script
    /// (`m:scr m:val="double-struck"`, L-SCR-DOUBLESTRUCK, G3 math
    /// laws verbale `TMP\g3\diag-math\verbale.md` legge 4): the
    /// literal text kept VERBATIM - the engine owns the
    /// character-level mapping onto the Mathematical Alphanumeric
    /// codepoints (the U+1D400 block with the Unicode holes, 'Z' ->
    /// U+2124) with the availability check (a codepoint no cascade
    /// face carries stays the base letter, the measured LO inertia;
    /// every other `m:scr` value maps nothing - the plain
    /// [`MathNode::TextRun`]).
    DoubleStruckRun(String),
    /// One fraction (`m:f`): numerator and denominator.
    Fraction {
        num: Vec<MathNode>,
        den: Vec<MathNode>,
    },
    /// One superscript (`m:sSup`): base and superscript.
    Sup {
        base: Vec<MathNode>,
        sup: Vec<MathNode>,
    },
    /// One subscript (`m:sSub`): base and subscript.
    Sub {
        base: Vec<MathNode>,
        sub: Vec<MathNode>,
    },
    /// One combined script (`m:sSubSup`, T29): base, subscript and
    /// superscript on the same base - the census counts 233
    /// instances on the scientific papers and the measured law is
    /// the Sup/Sub pair sharing the base's ink end.
    SubSup {
        base: Vec<MathNode>,
        sub: Vec<MathNode>,
        sup: Vec<MathNode>,
    },
    /// One delimiter pair (`m:d`, T29): the elements with its
    /// `begChr` and `endChr` (the ASCII parentheses by default; an
    /// empty value suppresses the side, ECMA-376). The census counts
    /// 226 instances on the scientific papers.
    ///
    /// L-DMULTIE (G3 math laws, verbale `TMP\g3\diag-math\verbale.md`
    /// legge 2): an `m:d` may carry N `m:e` siblings - the pandoc
    /// conditional-probability shapes ("Pr(0|0, s)", 39 zones on
    /// L6-239, the only carrier of the park) - rendered in order
    /// with the `sepChr` between consecutive elements. A single
    /// `m:e` (every document of the old perimeter) keeps the T29
    /// shape: `elems` holds exactly one list.
    Delim {
        /// The `m:e` element contents, in document order.
        elems: Vec<Vec<MathNode>>,
        beg: String,
        end: String,
        /// The `m:sepChr` (L-DMULTIE): `|` by default (ECMA-376 -
        /// also without any declaration in `m:dPr`), honored when
        /// explicit; an empty value suppresses the separator.
        sep: String,
    },
    /// One n-ary operator (`m:nary`, T29): the `m:chr` glyph (the
    /// integral by default), the `m:sub`/`m:sup` limits and the
    /// `m:e` base. The census counts 245 instances on the papers.
    Nary {
        op: String,
        sub: Vec<MathNode>,
        sup: Vec<MathNode>,
        base: Vec<MathNode>,
    },
    /// One matrix (`m:m`, T29): the `m:mr` rows, each a vector of
    /// `m:e` cells (construct lists). The census counts 157
    /// instances on the papers.
    Matrix { rows: Vec<Vec<Vec<MathNode>>> },
    /// One equation array (`m:eqArr`, T29): one `m:e` equation per
    /// row, stacked vertically. The census counts 50 instances on
    /// the papers.
    EqArr { rows: Vec<Vec<MathNode>> },
    /// One lower limit (`m:limLow`, T29): the base with its `m:lim`
    /// below. The census counts 82 instances on the papers.
    LimLow {
        base: Vec<MathNode>,
        lim: Vec<MathNode>,
    },
    /// One upper limit (`m:limUpp`, T29b): the base with its `m:lim`
    /// above - the exact mirror of `LimLow`. One instance on the
    /// heaviest paper.
    LimUpp {
        base: Vec<MathNode>,
        lim: Vec<MathNode>,
    },
    /// One accent (`m:acc`, T29): the base with its `m:chr` accent
    /// above (the combining circumflex by default). The census
    /// counts 121 instances on the papers.
    Acc { base: Vec<MathNode>, chr: String },
    /// One radical (`m:rad`, DOCX-NEW causa 17): the base with its
    /// optional degree (`m:deg`; `m:degHide` suppresses it - the
    /// plain square root). The census counts 4 instances on the
    /// equation carriers (L6-64/79/81/86).
    Radical {
        deg: Option<Vec<MathNode>>,
        base: Vec<MathNode>,
    },
    /// One function (`m:func`, DOCX-NEW causa 17): the upright
    /// `m:fName` runs inline with the `m:e` argument at the same
    /// baseline (the synthetic LO probe). The census counts 20
    /// instances (L6-62/79/80/86).
    Func {
        name: Vec<MathNode>,
        base: Vec<MathNode>,
    },
    /// One group character (`m:groupChr`, DOCX-NEW causa 17): the
    /// stretchy `m:chr` glyph above (`m:pos` top) or below (bot) the
    /// `m:e` group. One instance on the catalog carrier L6-86.
    GroupChr {
        base: Vec<MathNode>,
        chr: String,
        pos_top: bool,
    },
    /// One pre-script pair (`m:sPre`, DOCX-NEW causa 17): the `m:sub`
    /// and `m:sup` scripts to the LEFT of the `m:e` base, at script
    /// size. One instance on the catalog carrier L6-86.
    SPre {
        base: Vec<MathNode>,
        sub: Vec<MathNode>,
        sup: Vec<MathNode>,
    },
}
