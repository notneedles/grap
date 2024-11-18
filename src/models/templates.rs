use askama_axum::Template;

#[derive(Default, Template)]
#[template(path = "auth/home.html")]
pub struct Home {
    pub title: String,
    pub from_protected: bool,
}

#[derive(Default, Template)]
#[template(path = "auth/login.html")]
pub struct Login {
    pub title: String,
    pub from_protected: bool,
}

#[derive(Default, Template)]
#[template(path = "auth/register.html")]
pub struct Register {
    pub title: String,
    pub from_protected: bool,
}

#[derive(Default, Template)]
#[template(path = "error/404.html")]
pub struct NotFound {
    pub title: String,
    pub from_protected: bool,
}

#[derive(Default, Template)]
#[template(path = "dashboard/home.html")]
pub struct HomeDashboard {
    pub title: String,
    pub from_protected: bool,
}
