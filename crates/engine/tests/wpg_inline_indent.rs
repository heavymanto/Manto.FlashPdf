// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! G3 (law L-VML-M28): an INLINE wpg group rides the HOST paragraph
//! pen - its rules shift with the host paragraph's resolved left
//! indent. The measured law (probe `TMP\l-vml-m28\indentprobe.py`,
//! LibreOffice): x = the host `w:ind left` + the child offset
//! (561 tw = 28.05 pt; with the child offset the golden draws the
//! L5-227 full-width rules at 28.35 pt). The carrier fragment is
//! VERBATIM from the document (Group 399: wp:inline, the top group
//! 6847205 x 43815 EMU over chExt 10783 x 69, the identity nested
//! groups, the extLst extensions).

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="0"/></w:pPr></w:pPrDefault>"#,
            r#"</w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// The VERBATIM inline-group AlternateContent of the L5-227 carrier
/// (Group 399, byte-copied from word/document.xml).
const INLINE_AC: &str = r#"<mc:AlternateContent><mc:Choice Requires="wpg"><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="6847205" cy="43815"/><wp:effectExtent l="3810" t="5080" r="6985" b="8255"/><wp:docPr id="409" name="Group 399"/><wp:cNvGraphicFramePr><a:graphicFrameLocks xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"/></wp:cNvGraphicFramePr><a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingGroup"><wpg:wgp><wpg:cNvGrpSpPr><a:grpSpLocks/></wpg:cNvGrpSpPr><wpg:grpSpPr bwMode="auto"><a:xfrm><a:off x="0" y="0"/><a:ext cx="6847205" cy="43815"/><a:chOff x="0" y="0"/><a:chExt cx="10783" cy="69"/></a:xfrm></wpg:grpSpPr><wpg:grpSp><wpg:cNvPr id="410" name="Group 402"/><wpg:cNvGrpSpPr><a:grpSpLocks/></wpg:cNvGrpSpPr><wpg:grpSpPr bwMode="auto"><a:xfrm><a:off x="6" y="6"/><a:ext cx="10772" cy="2"/><a:chOff x="6" y="6"/><a:chExt cx="10772" cy="2"/></a:xfrm></wpg:grpSpPr><wps:wsp><wps:cNvPr id="411" name="Freeform 403"/><wps:cNvSpPr><a:spLocks/></wps:cNvSpPr><wps:spPr bwMode="auto"><a:xfrm><a:off x="6" y="6"/><a:ext cx="10772" cy="2"/></a:xfrm><a:custGeom><a:avLst/><a:gdLst><a:gd name="T0" fmla="+- 0 6 6"/><a:gd name="T1" fmla="*/ T0 w 10772"/><a:gd name="T2" fmla="+- 0 10777 6"/><a:gd name="T3" fmla="*/ T2 w 10772"/></a:gdLst><a:ahLst/><a:cxnLst><a:cxn ang="0"><a:pos x="T1" y="0"/></a:cxn><a:cxn ang="0"><a:pos x="T3" y="0"/></a:cxn></a:cxnLst><a:rect l="0" t="0" r="r" b="b"/><a:pathLst><a:path w="10772"><a:moveTo><a:pt x="0" y="0"/></a:moveTo><a:lnTo><a:pt x="10771" y="0"/></a:lnTo></a:path></a:pathLst></a:custGeom><a:noFill/><a:ln w="7239"><a:solidFill><a:srgbClr val="000000"/></a:solidFill><a:round/><a:headEnd/><a:tailEnd/></a:ln><a:extLst><a:ext uri="{909E8E84-426E-40DD-AFC4-6F175D3DCCD1}"><a14:hiddenFill xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main"><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill></a14:hiddenFill></a:ext></a:extLst></wps:spPr><wps:bodyPr rot="0" vert="horz" wrap="square" lIns="91440" tIns="45720" rIns="91440" bIns="45720" anchor="t" anchorCtr="0" upright="1"><a:noAutofit/></wps:bodyPr></wps:wsp></wpg:grpSp><wpg:grpSp><wpg:cNvPr id="412" name="Group 400"/><wpg:cNvGrpSpPr><a:grpSpLocks/></wpg:cNvGrpSpPr><wpg:grpSpPr bwMode="auto"><a:xfrm><a:off x="6" y="63"/><a:ext cx="10772" cy="2"/><a:chOff x="6" y="63"/><a:chExt cx="10772" cy="2"/></a:xfrm></wpg:grpSpPr><wps:wsp><wps:cNvPr id="413" name="Freeform 401"/><wps:cNvSpPr><a:spLocks/></wps:cNvSpPr><wps:spPr bwMode="auto"><a:xfrm><a:off x="6" y="63"/><a:ext cx="10772" cy="2"/></a:xfrm><a:custGeom><a:avLst/><a:gdLst><a:gd name="T0" fmla="+- 0 6 6"/><a:gd name="T1" fmla="*/ T0 w 10772"/><a:gd name="T2" fmla="+- 0 10777 6"/><a:gd name="T3" fmla="*/ T2 w 10772"/></a:gdLst><a:ahLst/><a:cxnLst><a:cxn ang="0"><a:pos x="T1" y="0"/></a:cxn><a:cxn ang="0"><a:pos x="T3" y="0"/></a:cxn></a:cxnLst><a:rect l="0" t="0" r="r" b="b"/><a:pathLst><a:path w="10772"><a:moveTo><a:pt x="0" y="0"/></a:moveTo><a:lnTo><a:pt x="10771" y="0"/></a:lnTo></a:path></a:pathLst></a:custGeom><a:noFill/><a:ln w="7239"><a:solidFill><a:srgbClr val="000000"/></a:solidFill><a:round/><a:headEnd/><a:tailEnd/></a:ln><a:extLst><a:ext uri="{909E8E84-426E-40DD-AFC4-6F175D3DCCD1}"><a14:hiddenFill xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main"><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill></a14:hiddenFill></a:ext></a:extLst></wps:spPr><wps:bodyPr rot="0" vert="horz" wrap="square" lIns="91440" tIns="45720" rIns="91440" bIns="45720" anchor="t" anchorCtr="0" upright="1"><a:noAutofit/></wps:bodyPr></wps:wsp></wpg:grpSp></wpg:wgp></a:graphicData></a:graphic></wp:inline></w:drawing></mc:Choice><mc:Fallback><w:pict><v:group w14:anchorId="4A38BD85" id="Group 399" o:spid="_x0000_s1026" style="width:539.15pt;height:3.45pt;mso-position-horizontal-relative:char;mso-position-vertical-relative:line" coordsize="10783,69" o:gfxdata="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&#xA;AAQABADzAAAAQwcAAAAA&#xA;"><v:group id="Group 402" o:spid="_x0000_s1027" style="position:absolute;left:6;top:6;width:10772;height:2" coordorigin="6,6" coordsize="10772,2" o:gfxdata="UEsDBBQABgAIAAAAIQDb4fbL7gAAAIUBAAATAAAAW0NvbnRlbnRfVHlwZXNdLnhtbHyQz07DMAyH&#xA;70i8Q+QralM4IITa7kDhCAiNB7ASt43WOlEcyvb2pNu4IODoPz9/n1xv9vOkForiPDdwXVagiI23&#xA;jocG3rdPxR0oScgWJ8/UwIEENu3lRb09BBKV0ywNjCmFe63FjDSjlD4Q50nv44wpl3HQAc0OB9I3&#xA;VXWrjedEnIq03oC27qjHjympx31un0wiTQLq4bS4shrAECZnMGVTvbD9QSnOhDInjzsyuiBXWQP0&#xA;r4R18jfgnHvJr4nOknrFmJ5xzhraRtHWf3Kkpfz/yGo5S+H73hkquyhdjr3R8m2lj09svwAAAP//&#xA;AwBQSwMEFAAGAAgAAAAhAFr0LFu/AAAAFQEAAAsAAABfcmVscy8ucmVsc2zPwWrDMAwG4Ptg72B0&#xA;X5TuUMaI01uh19I+gLGVxCy2jGSy9e1nemrHjpL4P0nD4SetZiPRyNnCruvBUPYcYp4tXC/Htw8w&#xA;Wl0ObuVMFm6kcBhfX4Yzra62kC6xqGlKVgtLreUTUf1CyWnHhXKbTCzJ1VbKjMX5LzcTvvf9HuXR&#xA;gPHJNKdgQU5hB+ZyK23zHztFL6w81c5zQp6m6P9TMfB3PtPWFCczVQtB9N4U2rp2HOA44NMz4y8A&#xA;AAD//wMAUEsDBBQABgAIAAAAIQCjc68FwwAAANwAAAAPAAAAZHJzL2Rvd25yZXYueG1sRE/LasJA&#xA;FN0X/IfhCu6aSWpbJDqKhLZ0IQVNQdxdMtckmLkTMtM8/r6zEFweznuzG00jeupcbVlBEsUgiAur&#xA;ay4V/OafzysQziNrbCyTgokc7Lazpw2m2g58pP7kSxFC2KWooPK+TaV0RUUGXWRb4sBdbWfQB9iV&#xA;Unc4hHDTyJc4fpcGaw4NFbaUVVTcTn9GwdeAw36ZfPSH2zWbLvnbz/mQkFKL+bhfg/A0+of47v7W&#xA;Cl6TMD+cCUdAbv8BAAD//wMAUEsBAi0AFAAGAAgAAAAhANvh9svuAAAAhQEAABMAAAAAAAAAAAAA&#xA;AAAAAAAAAFtDb250ZW50X1R5cGVzXS54bWxQSwECLQAUAAYACAAAACEAWvQsW78AAAAVAQAACwAA&#xA;AAAAAAAAAAAAAAAfAQAAX3JlbHMvLnJlbHNQSwECLQAUAAYACAAAACEAo3OvBcMAAADcAAAADwAA&#xA;AAAAAAAAAAAAAAAHAgAAZHJzL2Rvd25yZXYueG1sUEsFBgAAAAADAAMAtwAAAPcCAAAAAA==&#xA;"><v:shape id="Freeform 403" o:spid="_x0000_s1028" style="position:absolute;left:6;top:6;width:10772;height:2;visibility:visible;mso-wrap-style:square;v-text-anchor:top" coordsize="10772,2" o:gfxdata="UEsDBBQABgAIAAAAIQDb4fbL7gAAAIUBAAATAAAAW0NvbnRlbnRfVHlwZXNdLnhtbHyQz07DMAyH&#xA;70i8Q+QralM4IITa7kDhCAiNB7ASt43WOlEcyvb2pNu4IODoPz9/n1xv9vOkForiPDdwXVagiI23&#xA;jocG3rdPxR0oScgWJ8/UwIEENu3lRb09BBKV0ywNjCmFe63FjDSjlD4Q50nv44wpl3HQAc0OB9I3&#xA;VXWrjedEnIq03oC27qjHjympx31un0wiTQLq4bS4shrAECZnMGVTvbD9QSnOhDInjzsyuiBXWQP0&#xA;r4R18jfgnHvJr4nOknrFmJ5xzhraRtHWf3Kkpfz/yGo5S+H73hkquyhdjr3R8m2lj09svwAAAP//&#xA;AwBQSwMEFAAGAAgAAAAhAFr0LFu/AAAAFQEAAAsAAABfcmVscy8ucmVsc2zPwWrDMAwG4Ptg72B0&#xA;X5TuUMaI01uh19I+gLGVxCy2jGSy9e1nemrHjpL4P0nD4SetZiPRyNnCruvBUPYcYp4tXC/Htw8w&#xA;Wl0ObuVMFm6kcBhfX4Yzra62kC6xqGlKVgtLreUTUf1CyWnHhXKbTCzJ1VbKjMX5LzcTvvf9HuXR&#xA;gPHJNKdgQU5hB+ZyK23zHztFL6w81c5zQp6m6P9TMfB3PtPWFCczVQtB9N4U2rp2HOA44NMz4y8A&#xA;AAD//wMAUEsDBBQABgAIAAAAIQDKcMghwwAAANwAAAAPAAAAZHJzL2Rvd25yZXYueG1sRI9Bi8Iw&#xA;FITvwv6H8ARvmlYWKdUouqDserN68fZonk2xeSlN1Lq/3iwseBxm5htmseptI+7U+dqxgnSSgCAu&#xA;na65UnA6bscZCB+QNTaOScGTPKyWH4MF5to9+ED3IlQiQtjnqMCE0OZS+tKQRT9xLXH0Lq6zGKLs&#xA;Kqk7fES4beQ0SWbSYs1xwWBLX4bKa3GzCnbn39neZCdZH906q1xx3iT2R6nRsF/PQQTqwzv83/7W&#xA;Cj7TFP7OxCMgly8AAAD//wMAUEsBAi0AFAAGAAgAAAAhANvh9svuAAAAhQEAABMAAAAAAAAAAAAA&#xA;AAAAAAAAAFtDb250ZW50X1R5cGVzXS54bWxQSwECLQAUAAYACAAAACEAWvQsW78AAAAVAQAACwAA&#xA;AAAAAAAAAAAAAAAfAQAAX3JlbHMvLnJlbHNQSwECLQAUAAYACAAAACEAynDIIcMAAADcAAAADwAA&#xA;AAAAAAAAAAAAAAAHAgAAZHJzL2Rvd25yZXYueG1sUEsFBgAAAAADAAMAtwAAAPcCAAAAAA==&#xA;" path="m,l10771,e" filled="f" strokeweight=".57pt"><v:path arrowok="t" o:connecttype="custom" o:connectlocs="0,0;10771,0" o:connectangles="0,0"/></v:shape></v:group><v:group id="Group 400" o:spid="_x0000_s1029" style="position:absolute;left:6;top:63;width:10772;height:2" coordorigin="6,63" coordsize="10772,2" o:gfxdata="UEsDBBQABgAIAAAAIQDb4fbL7gAAAIUBAAATAAAAW0NvbnRlbnRfVHlwZXNdLnhtbHyQz07DMAyH&#xA;70i8Q+QralM4IITa7kDhCAiNB7ASt43WOlEcyvb2pNu4IODoPz9/n1xv9vOkForiPDdwXVagiI23&#xA;jocG3rdPxR0oScgWJ8/UwIEENu3lRb09BBKV0ywNjCmFe63FjDSjlD4Q50nv44wpl3HQAc0OB9I3&#xA;VXWrjedEnIq03oC27qjHjympx31un0wiTQLq4bS4shrAECZnMGVTvbD9QSnOhDInjzsyuiBXWQP0&#xA;r4R18jfgnHvJr4nOknrFmJ5xzhraRtHWf3Kkpfz/yGo5S+H73hkquyhdjr3R8m2lj09svwAAAP//&#xA;AwBQSwMEFAAGAAgAAAAhAFr0LFu/AAAAFQEAAAsAAABfcmVscy8ucmVsc2zPwWrDMAwG4Ptg72B0&#xA;X5TuUMaI01uh19I+gLGVxCy2jGSy9e1nemrHjpL4P0nD4SetZiPRyNnCruvBUPYcYp4tXC/Htw8w&#xA;Wl0ObuVMFm6kcBhfX4Yzra62kC6xqGlKVgtLreUTUf1CyWnHhXKbTCzJ1VbKjMX5LzcTvvf9HuXR&#xA;gPHJNKdgQU5hB+ZyK23zHztFL6w81c5zQp6m6P9TMfB3PtPWFCczVQtB9N4U2rp2HOA44NMz4y8A&#xA;AAD//wMAUEsDBBQABgAIAAAAIQA87ZTpxAAAANwAAAAPAAAAZHJzL2Rvd25yZXYueG1sRI9Bi8Iw&#xA;FITvwv6H8Ba8aVpXF6lGEdkVDyKoC+Lt0TzbYvNSmmxb/70RBI/DzHzDzJedKUVDtSssK4iHEQji&#xA;1OqCMwV/p9/BFITzyBpLy6TgTg6Wi4/eHBNtWz5Qc/SZCBB2CSrIva8SKV2ak0E3tBVx8K62NuiD&#xA;rDOpa2wD3JRyFEXf0mDBYSHHitY5pbfjv1GwabFdfcU/ze52Xd8vp8n+vItJqf5nt5qB8NT5d/jV&#xA;3moF43gEzzPhCMjFAwAA//8DAFBLAQItABQABgAIAAAAIQDb4fbL7gAAAIUBAAATAAAAAAAAAAAA&#xA;AAAAAAAAAABbQ29udGVudF9UeXBlc10ueG1sUEsBAi0AFAAGAAgAAAAhAFr0LFu/AAAAFQEAAAsA&#xA;AAAAAAAAAAAAAAAAHwEAAF9yZWxzLy5yZWxzUEsBAi0AFAAGAAgAAAAhADztlOnEAAAA3AAAAA8A&#xA;AAAAAAAAAAAAAAAABwIAAGRycy9kb3ducmV2LnhtbFBLBQYAAAAAAwADALcAAAD4AgAAAAA=&#xA;"><v:shape id="Freeform 401" o:spid="_x0000_s1030" style="position:absolute;left:6;top:63;width:10772;height:2;visibility:visible;mso-wrap-style:square;v-text-anchor:top" coordsize="10772,2" o:gfxdata="UEsDBBQABgAIAAAAIQDb4fbL7gAAAIUBAAATAAAAW0NvbnRlbnRfVHlwZXNdLnhtbHyQz07DMAyH&#xA;70i8Q+QralM4IITa7kDhCAiNB7ASt43WOlEcyvb2pNu4IODoPz9/n1xv9vOkForiPDdwXVagiI23&#xA;jocG3rdPxR0oScgWJ8/UwIEENu3lRb09BBKV0ywNjCmFe63FjDSjlD4Q50nv44wpl3HQAc0OB9I3&#xA;VXWrjedEnIq03oC27qjHjympx31un0wiTQLq4bS4shrAECZnMGVTvbD9QSnOhDInjzsyuiBXWQP0&#xA;r4R18jfgnHvJr4nOknrFmJ5xzhraRtHWf3Kkpfz/yGo5S+H73hkquyhdjr3R8m2lj09svwAAAP//&#xA;AwBQSwMEFAAGAAgAAAAhAFr0LFu/AAAAFQEAAAsAAABfcmVscy8ucmVsc2zPwWrDMAwG4Ptg72B0&#xA;X5TuUMaI01uh19I+gLGVxCy2jGSy9e1nemrHjpL4P0nD4SetZiPRyNnCruvBUPYcYp4tXC/Htw8w&#xA;Wl0ObuVMFm6kcBhfX4Yzra62kC6xqGlKVgtLreUTUf1CyWnHhXKbTCzJ1VbKjMX5LzcTvvf9HuXR&#xA;gPHJNKdgQU5hB+ZyK23zHztFL6w81c5zQp6m6P9TMfB3PtPWFCczVQtB9N4U2rp2HOA44NMz4y8A&#xA;AAD//wMAUEsDBBQABgAIAAAAIQBV7vPNwwAAANwAAAAPAAAAZHJzL2Rvd25yZXYueG1sRI9Pi8Iw&#xA;FMTvwn6H8IS9aeofpHSN4grK6s3qxdujedsUm5fSRO3upzeC4HGYmd8w82Vna3Gj1leOFYyGCQji&#xA;wumKSwWn42aQgvABWWPtmBT8kYfl4qM3x0y7Ox/olodSRAj7DBWYEJpMSl8YsuiHriGO3q9rLYYo&#xA;21LqFu8Rbms5TpKZtFhxXDDY0NpQccmvVsH2/D/bm/Qkq6NbpaXLz9+J3Sn12e9WXyACdeEdfrV/&#xA;tILpaALPM/EIyMUDAAD//wMAUEsBAi0AFAAGAAgAAAAhANvh9svuAAAAhQEAABMAAAAAAAAAAAAA&#xA;AAAAAAAAAFtDb250ZW50X1R5cGVzXS54bWxQSwECLQAUAAYACAAAACEAWvQsW78AAAAVAQAACwAA&#xA;AAAAAAAAAAAAAAAfAQAAX3JlbHMvLnJlbHNQSwECLQAUAAYACAAAACEAVe7zzcMAAADcAAAADwAA&#xA;AAAAAAAAAAAAAAAHAgAAZHJzL2Rvd25yZXYueG1sUEsFBgAAAAADAAMAtwAAAPcCAAAAAA==&#xA;" path="m,l10771,e" filled="f" strokeweight=".57pt"><v:path arrowok="t" o:connecttype="custom" o:connectlocs="0,0;10771,0" o:connectangles="0,0"/></v:shape></v:group><w10:anchorlock/></v:group></w:pict></mc:Fallback></mc:AlternateContent>"#;

fn compose_with_indent(tag: &str, indent: Option<i32>) -> Composed {
    let dir = TempDir::new(tag);
    let ind = match indent {
        Some(tw) => format!(r#"<w:pPr><w:ind w:left="{tw}"/></w:pPr>"#),
        None => String::new(),
    };
    let spec = DocxSpec::a4(&["corpo"])
        .with_extra_body(&format!(
            concat!(
                r#"<w:p xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing""#,
                r#" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006""#,
                r#" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape""#,
                r#" xmlns:wpg="http://schemas.microsoft.com/office/word/2010/wordprocessingGroup">"#,
                r#"{ind}<w:r>{ac}</w:r></w:p>"#,
            ),
            ind = ind,
            ac = INLINE_AC,
        ))
        .with_styles(&styles());
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The x of the leftmost two-point stroked rule of page 1.
fn leftmost_rule_x(composed: &Composed) -> i32 {
    let page = &composed.document.pages[0];
    let mut xs: Vec<i32> = page
        .freeforms
        .iter()
        .filter(|f| f.stroke.is_some() && f.subpaths.iter().any(|s| s.len() == 2))
        .map(|f| f.x_tw.get())
        .collect();
    xs.sort_unstable();
    *xs.first().expect("the inline group paints its rules")
}

#[test]
fn an_inline_group_rule_rides_the_host_paragraph_indent() {
    // The law: the SAME carrier fragment under a host with and
    // without the indent - the rule shifts by exactly the indent
    // (561 tw = 28.05 pt; with the child offset 6 tw the golden
    // draws at 28.35 pt).
    let plain = compose_with_indent("wpginline-plain", None);
    let indented = compose_with_indent("wpginline-indent", Some(561));
    let delta = leftmost_rule_x(&indented) - leftmost_rule_x(&plain);
    assert_eq!(
        delta, 561,
        "the inline group rule shifts with the host paragraph indent"
    );
}
