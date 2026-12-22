use regex::Regex;
use scraper::{ElementRef, Html, Selector};
use std::collections::HashMap;
use std::env;
use std::fs;
use std::process::ExitCode;

const PORTFOLIO_URL: &str = "https://ssnb.x.moneyforward.com/bs/portfolio";

// 資産データを保持する構造体
#[derive(Default,Debug)]
struct Portfolio {
    total: f64,
    money: f64,
    treasury: f64,
    mmf: f64,
    reit: f64,
    us_treasury_map: HashMap<i32, i64>,
}

impl Portfolio {
    fn stock(&self) -> f64 {
        self.total - self.money - self.treasury - self.reit - self.mmf
    }

    fn print_ratios(&self) {
        let total = self.total;
        println!("\n## 比率");
        let list = [
            ("株式", self.stock()),
            ("債券", self.treasury),
            ("REIT", self.reit),
            (" MMF", self.mmf),
            ("現金", self.money),
        ];
        for (label, val) in list {
            println!("{}: {:.2}%", label, val / total * 100.0);
        }

        if !self.us_treasury_map.is_empty() {
            let us_total: i64 = self.us_treasury_map.values().sum();
            println!("(米国債: {:.2}%)", (us_total as f64) / total * 100.0);
        }
    }
}

// ヘルパー関数: 要素からテキストを取得してカンマを除去し、連続する空白を1つにまとめる
fn clean_text(e: ElementRef) -> String {
    let text = e.text().collect::<String>().replace(',', "");
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

// ヘルパー関数: セレクタに最初に一致する要素を取得
fn find<'a>(doc: &'a Html, selector: &str) -> Option<ElementRef<'a>> {
    doc.select(&Selector::parse(selector).unwrap()).next()
}

fn require<'a>(doc: &'a Html, selector: &str) -> Result<ElementRef<'a>, String> {
    find(doc, selector).ok_or_else(|| {
        format!("{selector} が見つかりません。ログインした状態で {PORTFOLIO_URL} を保存したHTMLか確認してください")
    })
}

// ヘルパー関数: 表を1行1要素のテキストに変換 (セルはタブ区切り)
fn table_rows(table: ElementRef) -> Vec<String> {
    let cell = Selector::parse("th, td").unwrap();
    table
        .select(&Selector::parse("tr").unwrap())
        .map(|tr| tr.select(&cell).map(clean_text).collect::<Vec<_>>().join("\t"))
        .collect()
}

// ヘルパー関数: テキストから正規表現で最初の数値を抽出
fn extract_f64(text: &str, pattern: &str) -> Option<f64> {
    Regex::new(pattern).unwrap().captures(text)?.get(1)?.as_str().parse().ok()
}

fn parse(html: &str) -> Result<Portfolio, String> {
    let doc = Html::parse_document(html);
    let mut p = Portfolio::default();

    // 1. 資産総額
    let total_text = clean_text(require(&doc, ".heading-radius-box")?);
    p.total = extract_f64(&total_text, r"(\d+)円")
        .filter(|&total| total > 0.0)
        .ok_or("資産総額を読み取れません")?;

    // 2. 現金と債券
    let breakdown_text = table_rows(require(&doc, "table.table:nth-child(4)")?).join("\n");
    p.money = extract_f64(&breakdown_text, r"現金\S*\s+(\d+)円").unwrap_or(0.0);
    p.treasury = extract_f64(&breakdown_text, r"債券\s+(\d+)円").unwrap_or(0.0);

    // 3. 投資信託の振り分け
    let re_mmf = Regex::new(r"マネー・マーケット・ファンド.+\s+(\d+)円\s+[-\d]+円\s+[-\d]+円").unwrap();
    let re_treasury = Regex::new(r"債券.+\s+(\d+)円\s+[-\d]+円\s+[-\d]+円").unwrap();
    let re_reit = Regex::new(r"リート.+\s+(\d+)円\s+[-\d]+円\s+[-\d]+円").unwrap();
    for line in table_rows(require(&doc, ".table-mf")?) {
        if let Some(c) = re_mmf.captures(&line) {
            p.mmf += c[1].parse::<f64>().unwrap();
        } else if let Some(c) = re_treasury.captures(&line) {
            p.treasury += c[1].parse::<f64>().unwrap();
        } else if let Some(c) = re_reit.captures(&line) {
            p.reit += c[1].parse::<f64>().unwrap();
        }
    }

    // 4. 米国債（満期別）
    if let Some(table) = find(&doc, ".table-bd") {
        let re_us = Regex::new(r"米国国債.+\s+(\d{4})/\d+/\d+満期\s+(\d+)円").unwrap();
        for line in table_rows(table) {
            if let Some(c) = re_us.captures(&line) {
                let year: i32 = c[1].parse().unwrap();
                let amount: i64 = c[2].parse().unwrap();
                *p.us_treasury_map.entry(year).or_insert(0) += amount;
            }
        }
    }

    Ok(p)
}

fn show(path: &str) -> Result<(), String> {
    let html = fs::read_to_string(path).map_err(|e| format!("{path} を読み込めません: {e}"))?;
    let p = parse(&html)?;

    println!("## 資産総額\n{}円", p.total);
    p.print_ratios();

    if !p.us_treasury_map.is_empty() {
        println!("\n## 米国債満期");
        let mut years: Vec<_> = p.us_treasury_map.iter().collect();
        years.sort_by_key(|k| k.0);
        for (y, amt) in years {
            println!("{}年 {}円", y, amt);
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["show", path] => show(path),
        _ => Err(format!("使い方: moneyforward-portfolio show FILE\nFILE: {PORTFOLIO_URL} をブラウザで保存したHTML")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 実ページを模した架空のデータ
    const HTML: &str = r#"<html><body><section>
<h1>資産</h1><div class="heading-radius-box">資産総額：
 10,000,000円</div><p></p>
<table class="table"><tbody>
<tr><th><a>預金・現金</a></th><td>1,000,000円</td><td>10.00%</td></tr>
<tr><th><a>債券</a></th><td>2,000,000円</td><td>20.00%</td></tr>
</tbody></table></section>
<table class="table-bd"><tr><th>銘柄名</th><th>評価額</th></tr>
<tr><td>米国国債 4.0% 2030/5/15満期</td><td>1,500,000円</td></tr>
<tr><td>米国国債 3.0% 2030/8/15満期</td><td>500,000円</td></tr></table>
<table class="table-mf">
<tr><td>米ドル マネー・マーケット・ファンド</td><td>10</td><td>1</td><td>1</td><td>300,000円</td><td>-10円</td><td>2,000円</td><td>1%</td></tr>
<tr><td>先進国債券インデックス</td><td>10</td><td>1</td><td>1</td><td>400,000円</td><td>0円</td><td>-2,000円</td><td>1%</td></tr>
<tr><td>国内リートインデックス</td><td>10</td><td>1</td><td>1</td><td>500,000円</td>
 <td><span>10円</span></td><td>2,000円</td><td>1%</td></tr>
<tr><td>全世界株式</td><td>10</td><td>1</td><td>1</td><td>600,000円</td><td>10円</td><td>2,000円</td><td>1%</td></tr>
</table></body></html>"#;

    #[test]
    fn parses_portfolio() {
        let p = parse(HTML).unwrap();
        assert_eq!(p.total, 10_000_000.0);
        assert_eq!(p.money, 1_000_000.0);
        assert_eq!(p.treasury, 2_400_000.0);
        assert_eq!(p.mmf, 300_000.0);
        assert_eq!(p.reit, 500_000.0);
        assert_eq!(p.stock(), 5_800_000.0);
        assert_eq!(p.us_treasury_map, HashMap::from([(2030, 2_000_000)]));
    }

    #[test]
    fn parses_cash_label_with_suffix() {
        let html = HTML.replace("預金・現金", "預金・現金・暗号資産");
        assert_eq!(parse(&html).unwrap().money, 1_000_000.0);
    }

    #[test]
    fn rejects_other_pages() {
        assert!(parse("<html><title>ログイン</title></html>").is_err());
    }
}
