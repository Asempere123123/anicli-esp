use anyhow::{Ok, Result};
use scraper::{Html, Selector};

use crate::{
    client::{Client, HTTP},
    config::CONFIG,
    frontend::Frontend,
};

#[derive(Default)]
pub struct AnimeAv1DUB {
    series_links: Vec<String>,
    name: String,
}

impl Client for AnimeAv1DUB {
    fn get_animes(&mut self, query: &str) -> Result<Vec<String>> {
        let url = format!("https://animeav1.com/catalogo?search={}", query);
        let response = HTTP.get(url).send()?;
        let html = Html::parse_document(&response.text()?);

        self.series_links.clear();
        let mut series_names = Vec::new();

        for article in html.select(&Selector::parse("article").expect("Invalid selector")) {
            let link = article
                .select(&Selector::parse("a").expect("Invalid selector"))
                .next()
                .ok_or(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "No link found",
                ))?
                .attr("href")
                .ok_or(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "No link found",
                ))?;

            let tittle = article
                .select(&Selector::parse("h3").expect("Invalid selector"))
                .next()
                .ok_or(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "No tittle found",
                ))?
                .text()
                .next()
                .ok_or(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "No tittle found",
                ))?;

            self.series_links.push(link.to_owned());
            series_names.push(tittle.to_owned());
        }

        Ok(series_names)
    }

    fn select_anime(&mut self, idx: usize) -> Result<Vec<i32>> {
        let link = self
            .series_links
            .get(idx)
            .ok_or(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "Invalid index",
            ))?
            .to_owned();
        self.open_series(&link)
    }

    fn series_link(&self) -> &str {
        &self.name
    }

    fn open_series(&mut self, link: &str) -> Result<Vec<i32>> {
        self.name = link.to_owned();
        let url = format!("https://animeav1.com{}", self.name);
        let response = HTTP.get(url).send()?;

        let text = response.text()?;
        let mut episodes = Self::parse_embedded_episodes(&text);
        if episodes.is_empty() {
            let html = Html::parse_document(&text);
            for article in
                html.select(&Selector::parse("article.group\\/item").expect("Invalid selector"))
            {
                if let Some(n) = article
                    .select(&Selector::parse("span").expect("Invalid selector"))
                    .next()
                    .and_then(|span| span.text().next())
                    .and_then(|t| t.trim().parse().ok())
                {
                    episodes.push(n);
                }
            }
        }

        Ok(episodes)
    }

    fn get_episode_link(&mut self, episode: i32) -> Result<String> {
        let link = self.default_get_episode_link(episode)?;
        if CONFIG.read().unwrap().get_frontend() != Frontend::Mpv {
            return Ok(link);
        }

        self.get_episode_link_mpv(&link)
    }
}

impl AnimeAv1DUB {
    fn default_get_episode_link(&mut self, episode: i32) -> Result<String> {
        let url = format!("https://animeav1.com{}/{}", self.name, episode);
        let response = HTTP.get(url).send()?;
        let text = response.text()?;

        let pattern = r#"embeds:{"#;
        let start_text_idx = text.find(pattern).ok_or(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "Episode link not found",
        ))? + pattern.len();

        let pattern = r#"DUB:"#;
        let start_text_idx = text[start_text_idx..]
            .find(pattern)
            .ok_or(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "Server not found. Ten en cuenta que el episodio puede no estar doblado",
            ))?
            + pattern.len()
            + start_text_idx;

        let pattern = r#"server:"MP4Upload",url:""#;
        let start_text_idx = text[start_text_idx..]
            .find(pattern)
            .ok_or(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "Server not found",
            ))?
            + pattern.len()
            + start_text_idx;

        let pattern = "\"";
        let end_idx = text[start_text_idx..]
            .find(pattern)
            .ok_or(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "Episode link end not found",
            ))?
            + start_text_idx;

        Ok(text[start_text_idx..end_idx].to_owned().replace("\\", ""))
    }

    fn parse_embedded_episodes(text: &str) -> Vec<i32> {
        let pattern = "episodes:[";
        let Some(start) = text.find(pattern).map(|i| i + pattern.len()) else {
            return Vec::new();
        };
        let Some(end) = text[start..].find(']').map(|i| i + start) else {
            return Vec::new();
        };
        text[start..end]
            .split("number:")
            .skip(1)
            .filter_map(|s| s.split([',', '}']).next()?.trim().parse().ok())
            .collect()
    }

    fn get_episode_link_mpv(&mut self, link: &str) -> Result<String> {
        let response = HTTP.get(link).send()?;
        let text = response.text()?;

        let html = Html::parse_document(&text);
        if let Some(src) = html
            .select(&Selector::parse("video[src]").expect("Invalid selector"))
            .next()
            .and_then(|video| video.attr("src"))
        {
            return Ok(src.to_owned());
        }

        let pattern = r#"src: ""#;
        let start_text_idx = text.find(pattern).ok_or(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "Episode link not found",
        ))? + pattern.len();

        let pattern = "\"";
        let end_idx = text[start_text_idx..]
            .find(pattern)
            .ok_or(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "Episode link end not found",
            ))?
            + start_text_idx;

        Ok(text[start_text_idx..end_idx].to_owned().replace("\\", ""))
    }
}
