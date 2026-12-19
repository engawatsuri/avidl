use std::env;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::time::Duration;
use futures::stream::{self, StreamExt};
use reqwest::Client;

struct ImgUrl {
    tpl: String,
    ext: String,
}

impl ImgUrl {
    pub fn get(&self, a: &str, b: &str, c: &str) -> String {
        self.tpl.replacen("{}", a, 1).replacen("{}", b, 1).replacen("{}", c, 1)
    }
}

async fn download_chapter(client: Client, m: String, ch: i32) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let dir_name = format!("{:03}", ch);
    let dir_path = Path::new(&dir_name);
    let mut format = 0;
    if !dir_path.exists() {
        fs::create_dir_all(dir_path)?;
    }
    let mut img = 0;

    let origin = client.get(format!("https://mangarawad.online/manga/{}/chapter-{}", m, ch)).send().await?;
    let origin_html = if origin.status().is_success() {
        match origin.text().await {
            Ok(html) => {
                html
            }
            Err(e) => {
                println!("{:03}: no origin: {}", ch, e);
                return Ok(());
            }
        }
    } else {
        println!("{:03}: no origin", ch);
        return Ok(());
    };

    let target = vec![
        ImgUrl { tpl: "https://iphotomg.com/{}/chapter_{}/page_{}.jpg".to_string(), ext: "jpg".to_string() },
        ImgUrl { tpl: "https://iphotomg.com/{}/chapter_{}/page_{}.webp".to_string(), ext: "webp".to_string() },
        ImgUrl { tpl: "https://iphotomg.com/{}/chapter_{}/image_{}.webp".to_string(), ext: "webp".to_string() },
        ImgUrl { tpl: "https://iphotomg.com/{}/chapter_{}/{}.webp".to_string(), ext: "webp".to_string() },
    ];
    for t in &target {
        let url = t.get(&m, &ch.to_string(), &img.to_string());
        if origin_html.contains(&url) {
            break;
        }
        format += 1;
    }
    if format >= target.len() {
        println!("error: {:03}: no match format", ch);
        return Ok(());
    }
    loop {
        let url = target[format].get(&m, &ch.to_string(), &img.to_string());
        let file_name = format!("{:02}.{}", img, target[format].ext);
        let out_file = dir_path.join(file_name);
        if !origin_html.contains(&url) {
            println!("{:03}: {}", ch, img);
            break;
        }
        match client.get(&url).send().await {
            Ok(response) => {
                if let Ok(bytes) = response.bytes().await {
                    match image::load_from_memory(&bytes) {
                        Ok(_) => {
                            let mut file = File::create(out_file)?;
                            file.write_all(&bytes)?;
                        }
                        Err(e) => {
                            println!("{:03}: img: {}", ch, e);
                        }
                    }
                }
            }
            Err(e) => {
                println!("{:03}: img: {}", ch, e);
            }
        }
        img += 1;
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().collect();
    if args.len() < 4 {
        eprintln!("error: no match cmd");
        return Ok(());
    }

    // 共有して使うHTTPクライアントを作成
    let client = Client::builder().timeout(Duration::from_secs(10)).build()?;
    let concurrent_requests: usize = if args.len() > 4 { args[4].parse().unwrap() } else { 3 };
    println!("start (並行数: {})...", concurrent_requests);

    stream::iter(args[2].parse().unwrap()..=args[3].parse().unwrap()).for_each_concurrent(concurrent_requests, |ch| {
        let client_clone = client.clone();
        let m_clone = args[1].clone();
        async move {
            if let Err(e) = download_chapter(client_clone, m_clone, ch).await {
                eprintln!("{}: {}", ch, e);
            }
        }
    }).await;

    println!("finish");
    Ok(())
}
