# moneyforward-portfolio

1. 普段のブラウザで https://ssnb.x.moneyforward.com/accounts を開き、必要に応じて口座を更新する
2. https://ssnb.x.moneyforward.com/bs/portfolio を開き、「ウェブページ、完全」(HTML) 形式で保存する
3. 保存したHTMLを集計する

```
$ cargo run -r show portfolio.html
```

保存したHTMLには資産情報が含まれるので、リポジトリにコミットしないこと。
