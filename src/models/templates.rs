use askama_axum::Template;

#[derive(Template)]
#[template(path = "pages/home.html")]
pub struct Home {
    pub title: String,
}

#[derive(Template)]
#[template(path = "pages/login.html")]
pub struct Login {
    pub title: String,
}

#[derive(Template)]
#[template(path = "pages/register.html")]
pub struct Register {
    pub title: String,
}
