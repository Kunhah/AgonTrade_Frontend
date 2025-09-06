//use axum::{routing::get, Router, response::IntoResponse};
use axum::{response::Html as AxumHtml, routing::get, Router};
use actix_web::dev::Server;
//use axum::Server;
use tower_http::services::ServeDir;
use std::net::SocketAddr;
use tokio::net::TcpListener;
use yew::prelude::*;
use yew::ServerRenderer;

async fn ssr_handler() -> AxumHtml<String> {
    let content = ServerRenderer::<App>::new().render().await;
    
    /* let full_html = format!(
        r#"<!DOCTYPE html>
        <html lang="en">
        <head>
            <meta charset="UTF-8"/>
            <meta name="viewport" content="width=device-width, initial-scale=1.0"/>
            <title>Trading Bot Dashboard</title>
            <style>
                body {{ font-family: Arial, sans-serif; text-align: center; }}
                nav ul {{ list-style: none; padding: 0; }}
                nav li {{ display: inline; margin: 0 10px; }}
            </style>
            <link rel="stylesheet" type="text/css" href="css/bootstrap.css" />
            <link href="https://fonts.googleapis.com/css2?family=Roboto:wght@400;500;700;900&display=swap" rel="stylesheet"/>
            <link href="css/font-awesome.min.css" rel="stylesheet" />
            <link href="css/style.css" rel="stylesheet" />
            <link href="css/responsive.css" rel="stylesheet" />
        </head>
        <body>
            {}
        </body>
        </html>"#,
        content
    ); */
    /* let full_html = format!(
        r#"
            {}"#,
        content
    ); */

    AxumHtml(content)
}

#[tokio::main]
async fn main() {
    let app = Router::new()
        .route("/", get(ssr_handler))
        .nest_service("/css", ServeDir::new("css"))
        .nest_service("/images", ServeDir::new("images"));
        //.nest_service("/js", ServeDir::new("js"));

    // ✅ Bind to address correctly
    let listener = TcpListener::bind("127.0.0.1:8080").await.unwrap();

    // ✅ Proper way to serve the app in Axum 0.7
    axum::serve(listener, app.into_make_service())
        .await
        .unwrap();

    /* let addr = SocketAddr::from(([127, 0, 0, 1], 3000));
    println!("Server running at http://{}", addr);
    Server::bind(&addr)
        .serve(app.into_make_service())
        .await
        .unwrap(); */
}


#[function_component(App)]
pub fn app() -> Html {
    html! {
        <>
            <head>
                <html lang="en"></html>
                <meta charset="UTF-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1.0"/>
                <title>{"Trading Bot Dashboard"}</title>
                <style> 
                {"
                    body {{ font-family: Arial, sans-serif; text-align: center; }}
                    nav ul {{ list-style: none; padding: 0; }}
                    nav li {{ display: inline; margin: 0 10px; }}
                "}
                </style>
                <link rel="stylesheet" type="text/css" href="css/bootstrap.css" />
                <link href="https://fonts.googleapis.com/css2?family=Roboto:wght@400;500;700;900&display=swap" rel="stylesheet"/>
                <link href="css/font-awesome.min.css" rel="stylesheet" />
                <link href="css/style.css" rel="stylesheet" />
                <link href="css/responsive.css" rel="stylesheet" />
            </head>
            <body>
                <main>
                    <div class="hero_area">
                        <section class="slider_section ">
                        <div id="customCarousel1" class="carousel slide" data-ride="carousel">
                            <div class="carousel-inner">
                            <div class="carousel-item active">
                                <div class="container ">
                                <div class="row">
                                    <div class="col-md-6">
                                    <div class="detail-box">
                                        <h1>
                                        { "Fast & Secure
                                            Web Hosting" }
                                        </h1>
                                        <p>
                                        { "Anything embarrassing hidden in the middle of text. All the Lorem Ipsuanything embarrassing hidden in the middle of text. All the Lorem Ipsumm" }</p>
                                        <div class="btn-box">
                                        <a href="" class="btn-1">
                                            { "Read More" }
                                        </a>
                                        <a href="" class="btn-2">
                                            { "Contact Us" }
                                        </a>
                                        </div>
                                    </div>
                                    </div>
                                    <div class="col-md-6">
                                    <div class="row">
                                        <div class=" col-lg-10 mx-auto">
                                        <div class="img-box">
                                            <img src="/images/crypto.png" alt=""/>
                                        </div>
                                        </div>
                                    </div>
                                    </div>
                                </div>
                                </div>
                            </div>
                            <div class="carousel-item">
                                <div class="container ">
                                <div class="row">
                                    <div class="col-md-6">
                                    <div class="detail-box">
                                        <h1>
                                        { "Fast & Secure 
                                        Web Hosting" }
                                        </h1>
                                        <p>
                                        { "Anything embarrassing hidden in the middle of text. All the Lorem Ipsuanything embarrassing hidden in the middle of text. All the Lorem Ipsumm" } </p>
                                        <div class="btn-box">
                                        <a href="" class="btn-1">
                                            { "Read More" }
                                        </a>
                                        <a href="" class="btn-2">
                                            { "Contact Us" }
                                        </a>
                                        </div>
                                    </div>
                                    </div>
                                    <div class="col-md-6">
                                    <div class="row">
                                        <div class=" col-lg-10 mx-auto">
                                        <div class="img-box">
                                            <img src="images/cypto.png" alt=""/>
                                        </div>
                                        </div>
                                    </div>
                                    </div>
                                </div>
                                </div>
                            </div>
                            <div class="carousel-item">
                                <div class="container ">
                                <div class="row">
                                    <div class="col-md-6">
                                    <div class="detail-box">
                                        <h1>
                                        { "Fast & Secure 
                                        Web Hosting" }
                                        </h1>
                                        <p>
                                        { "Anything embarrassing hidden in the middle of text. All the Lorem Ipsuanything embarrassing hidden in the middle of text. All the Lorem Ipsumm" } </p>
                                        <div class="btn-box">
                                        <a href="" class="btn-1">
                                            { "Read More" }
                                        </a>
                                        <a href="" class="btn-2">
                                            { "Contact Us" }
                                        </a>
                                        </div>
                                    </div>
                                    </div>
                                    <div class="col-md-6">
                                    <div class="row">
                                        <div class=" col-lg-10 mx-auto">
                                        <div class="img-box">
                                            <img src="/images/crypto.png" alt=""/>
                                        </div>
                                        </div>
                                    </div>
                                    </div>
                                </div>
                                </div>
                            </div>
                            </div>
                            <div class="carousel_btn-box">
                            <a class="carousel-control-prev" href="#customCarousel1" role="button" data-slide="prev">
                                <i class="fa fa-angle-left" aria-hidden="true"></i>
                                <span class="sr-only">{ "Previous" }</span>
                            </a>
                            <a class="carousel-control-next" href="#customCarousel1" role="button" data-slide="next">
                                <i class="fa fa-angle-right" aria-hidden="true"></i>
                                <span class="sr-only">{ "Next" }</span>
                            </a>
                            </div>
                        </div>
                        </section>
                    </div>


                    <section class="service_section layout_padding">
                        <div class="container">
                        <div class="heading_container heading_center">
                            <h2>
                            { "Our Services" }
                            </h2>
                        </div>
                        </div>
                        <div class="container ">
                        <div class="row">
                            <div class="col-md-6 col-lg-4">
                            <div class="box ">
                                <div class="img-box">
                                <img src="/images/crypto.png" alt=""/>
                                </div>
                                <div class="detail-box">
                                <h4>
                                    {"Shared Hosting"}
                                </h4>
                                <p>
                                    {"Generators on the Internet tend to repeat predefined chunks as necessary"}
                                </p>
                                <a href="">
                                    {"Read More"}
                                    <i class="fa fa-long-arrow-right" aria-hidden="true"></i>

                                </a>
                                </div>
                            </div>
                            </div>
                            <div class="col-md-6 col-lg-4">
                            <div class="box ">
                                <div class="img-box">
                                <img src="/images/crypto.png" alt=""/>
                                </div>
                                <div class="detail-box">
                                <h4>
                                    {"Dedicated Hosting"}
                                </h4>
                                <p>
                                    {"Generators on the Internet tend to repeat predefined chunks as necessary"}
                                </p>
                                <a href="">
                                    {"Read More"}
                                    <i class="fa fa-long-arrow-right" aria-hidden="true"></i>

                                </a>
                                </div>
                            </div>
                            </div>
                            <div class="col-md-6 col-lg-4 ">
                            <div class="box ">
                                <div class="img-box">
                                <img src="/images/crypto.png" alt=""/>
                                </div>
                                <div class="detail-box">
                                <h4>
                                    {"Cloud Hosting"}
                                </h4>
                                <p>
                                    {"Generators on the Internet tend to repeat predefined chunks as necessary"}
                                </p>
                                <a href="">
                                    {"Read More"}
                                    <i class="fa fa-long-arrow-right" aria-hidden="true"></i>

                                </a>
                                </div>
                            </div>
                            </div>
                            <div class="col-md-6 col-lg-4">
                            <div class="box ">
                                <div class="img-box">
                                <img src="/images/crypto.png" alt=""/>
                                </div>
                                <div class="detail-box">
                                <h4>
                                    {"VPS Hosting"}
                                </h4>
                                <p>
                                    {"Generators on the Internet tend to repeat predefined chunks as necessary"}
                                </p>
                                <a href="">
                                    {"Read More"}
                                    <i class="fa fa-long-arrow-right" aria-hidden="true"></i>

                                </a>
                                </div>
                            </div>
                            </div>
                            <div class="col-md-6 col-lg-4">
                            <div class="box ">
                                <div class="img-box">
                                <img src="/images/crypto.png" alt=""/>
                                </div>
                                <div class="detail-box">
                                <h4>
                                    {"Wordpress Hosting"}
                                </h4>
                                <p>
                                    {"Generators on the Internet tend to repeat predefined chunks as necessary"}
                                </p>
                                <a href="">
                                    {"Read More"}
                                    <i class="fa fa-long-arrow-right" aria-hidden="true"></i>

                                </a>
                                </div>
                            </div>
                            </div>
                            <div class="col-md-6 col-lg-4">
                            <div class="box ">
                                <div class="img-box">
                                <img src="/images/crypto.png" alt=""/>
                                </div>
                                <div class="detail-box">
                                <h4>
                                    {"Domain Name"}
                                </h4>
                                <p>
                                    {"Generators on the Internet tend to repeat predefined chunks as necessary"}
                                </p>
                                <a href="">
                                    {"Read More"}
                                    <i class="fa fa-long-arrow-right" aria-hidden="true"></i>

                                </a>
                                </div>
                            </div>
                            </div>
                        </div>
                        </div>
                    </section>

                    <section class="about_section layout_padding-bottom">
                        <div class="container  ">
                        <div class="row">
                            <div class="col-md-6">
                            <div class="detail-box">
                                <div class="heading_container">
                                <h2>
                                    {"About Us"}
                                </h2>
                                </div>
                                <p>{ "Words which don't look even slightly believable. If you are going to use a passage of Lorem Ipsum, you need to be sure there isn't anything embarrassing hidden in the middle of text. All the Lorem Ipsum generators on the Internet tend to repeat predefined chunks" }</p>
                                <a href="">
                                {"Read More"}
                                </a>
                            </div>
                            </div>
                            <div class="col-md-6 ">
                            <div class="img-box">
                                <img src="/images/crypto.png" alt=""/>
                            </div>
                            </div>

                        </div>
                        </div>
                    </section>

                    <section class="server_section">
                        <div class="container ">
                        <div class="row">
                            <div class="col-md-6">
                            <div class="img-box">
                                <img src="/images/crypto.png" alt=""/>
                                <div class="play_btn">
                                <button>
                                    <i class="fa fa-play" aria-hidden="true"></i>
                                </button>
                                </div>
                            </div>
                            </div>
                            <div class="col-md-6">
                            <div class="detail-box">
                                <div class="heading_container">
                                <h2>
                                    {"Let us manage your server"}
                                </h2>
                                <p>
                                    { "Internet. It uses a dictionary of over 200 Latin words, combined with a handful of model sentence structures, to generate Lorem Ipsum which looks reasonable. The generated Lorem Ipsum is therefore" }
                                </p>
                                </div>
                                <a href="">
                                {"Read More"}
                                </a>
                            </div>
                            </div>
                        </div>
                        </div>
                    </section>

                    <section class="price_section layout_padding">
                        <div class="container">
                        <div class="heading_container heading_center">
                            <h2>
                            {"Our Pricing"}
                            </h2>
                        </div>
                        <div class="price_container ">
                            <div class="box">
                            <div class="detail-box">
                                <h2>{"$"} <span>{"49"}</span></h2>
                                <h6>
                                {"Startup"}
                                </h6>
                                <ul class="price_features">
                                <li>
                                    {"2GB RAM"}
                                </li>
                                <li>
                                    {"20GB SSD Cloud Storage"}
                                </li>
                                <li>
                                    {"Weekly Backups"}
                                </li>
                                <li>
                                    {"DDoS Protection"}
                                </li>
                                <li>
                                    {"Full Root Access"}
                                </li>
                                <li>
                                    {"24/7/365 Tech Support"}
                                </li>
                                </ul>
                            </div>
                            <div class="btn-box">
                                <a href="">
                                {"See Detail"}
                                </a>
                            </div>
                            </div>
                            <div class="box">
                            <div class="detail-box">
                                <h2>{"$"} <span>{"99"}</span></h2>
                                <h6>
                                {"Standard"}
                                </h6>
                                <ul class="price_features">
                                <li>
                                    {"4GB RAM"}
                                </li>
                                <li>
                                    {"50GB SSD Cloud Storage"}
                                </li>
                                <li>
                                    {"Weekly Backups"}
                                </li>
                                <li>
                                    {"DDoS Protection"}
                                </li>
                                <li>
                                    {"Full Root Access"}
                                </li>
                                <li>
                                    {"24/7/365 Tech Support"}
                                </li>
                                </ul>
                            </div>
                            <div class="btn-box">
                                <a href="">
                                {"See Detail"}
                                </a>
                            </div>
                            </div>
                            <div class="box">
                            <div class="detail-box">
                                <h2>{"$"} <span>{"149"}</span></h2>
                                <h6>
                                {"Business"}
                                </h6>
                                <ul class="price_features">
                                <li>
                                    {"8GB RAM"}
                                </li>
                                <li>
                                    {"100GB SSD Cloud Storage"}
                                </li>
                                <li>
                                    {"Weekly Backups"}
                                </li>
                                <li>
                                    {"DDoS Protection"}
                                </li>
                                <li>
                                    {"Full Root Access"}
                                </li>
                                <li>
                                    {"24/7/365 Tech Support"}
                                </li>
                                </ul>
                            </div>
                            <div class="btn-box">
                                <a href="">
                                {"See Detail"}
                                </a>
                            </div>
                            </div>
                        </div>
                        </div>
                    </section>

                    <section class="client_section ">
                        <div class="container">
                        <div class="heading_container heading_center">
                            <h2>
                            {"Testimonial"}
                            </h2>
                            <p>
                            {"Even slightly believable. If you are going to use a passage of Lorem Ipsum, you need to"}
                            </p>
                        </div>
                        </div>
                        <div class="container px-0">
                        <div id="customCarousel2" class="carousel  slide" data-ride="carousel">
                            <div class="carousel-inner">
                            <div class="carousel-item active">
                                <div class="container">
                                <div class="row">
                                    <div class="col-md-10 mx-auto">
                                    <div class="box">
                                        <div class="img-box">
                                        <img src="/images/crypto.png" alt=""/>
                                        </div>
                                        <div class="detail-box">
                                        <div class="client_info">
                                            <div class="client_name">
                                            <h5>
                                                {"Morojink"}
                                            </h5>
                                            <h6>
                                                {"Customer"}
                                            </h6>
                                            </div>
                                            <i class="fa fa-quote-left" aria-hidden="true"></i>
                                        </div>
                                        <p>
                                            {"Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor incididunt ut
                                            labore
                                            et
                                            dolore magna aliqua. Ut enim ad minim veniam, quis nostrud exercitation ullamco laboris nisi ut
                                            aliquip ex ea commodo consequat. Duis aute irure dolor in reprehenderit in voluptate velit esse
                                            cillum
                                            dolore eu fugia"}
                                        </p>
                                        </div>
                                    </div>
                                    </div>
                                </div>
                                </div>
                            </div>
                            <div class="carousel-item">
                                <div class="container">
                                <div class="row">
                                    <div class="col-md-10 mx-auto">
                                    <div class="box">
                                        <div class="img-box">
                                        <img src="/images/crypto.png" alt=""/>
                                        </div>
                                        <div class="detail-box">
                                        <div class="client_info">
                                            <div class="client_name">
                                            <h5>
                                                {"Morojink"}
                                            </h5>
                                            <h6>
                                                {"Customer"}
                                            </h6>
                                            </div>
                                            <i class="fa fa-quote-left" aria-hidden="true"></i>
                                        </div>
                                        <p>
                                            {"Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor incididunt ut
                                            labore
                                            et
                                            dolore magna aliqua. Ut enim ad minim veniam, quis nostrud exercitation ullamco laboris nisi ut
                                            aliquip ex ea commodo consequat. Duis aute irure dolor in reprehenderit in voluptate velit esse
                                            cillum
                                            dolore eu fugia"}
                                        </p>
                                        </div>
                                    </div>
                                    </div>
                                </div>
                                </div>
                            </div>
                            <div class="carousel-item">
                                <div class="container">
                                <div class="row">
                                    <div class="col-md-10 mx-auto">
                                    <div class="box">
                                        <div class="img-box">
                                        <img src="/images/crypto.png" alt=""/>
                                        </div>
                                        <div class="detail-box">
                                        <div class="client_info">
                                            <div class="client_name">
                                            <h5>
                                                {"Morojink"}
                                            </h5>
                                            <h6>
                                                {"Customer"}
                                            </h6>
                                            </div>
                                            <i class="fa fa-quote-left" aria-hidden="true"></i>
                                        </div>
                                        <p>
                                            {"Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor incididunt ut
                                            labore
                                            et
                                            dolore magna aliqua. Ut enim ad minim veniam, quis nostrud exercitation ullamco laboris nisi ut
                                            aliquip ex ea commodo consequat. Duis aute irure dolor in reprehenderit in voluptate velit esse
                                            cillum
                                            dolore eu fugia"}
                                        </p>
                                        </div>
                                    </div>
                                    </div>
                                </div>
                                </div>
                            </div>
                            </div>
                            <div class="carousel_btn-box">
                            <a class="carousel-control-prev" href="#customCarousel2" role="button" data-slide="prev">
                                <i class="fa fa-angle-left" aria-hidden="true"></i>
                                <span class="sr-only">{"Previous"}</span>
                            </a>
                            <a class="carousel-control-next" href="#customCarousel2" role="button" data-slide="next">
                                <i class="fa fa-angle-right" aria-hidden="true"></i>
                                <span class="sr-only">{"Next"}</span>
                            </a>
                            </div>
                        </div>
                        </div>
                    </section>

                    <section class="contact_section layout_padding-bottom">
                        <div class="container">
                        <div class="heading_container heading_center">
                            <h2>
                            {"Get In Touch"}
                            </h2>
                        </div>
                        <div class="row">
                            <div class="col-md-8 col-lg-6 mx-auto">
                            <div class="form_container">
                                <form action="">
                                <div>
                                    <input type="text" placeholder="Your Name" />
                                </div>
                                <div>
                                    <input type="email" placeholder="Your Email" />
                                </div>
                                <div>
                                    <input type="text" placeholder="Your Phone" />
                                </div>
                                <div>
                                    <input type="text" class="message-box" placeholder="Message" />
                                </div>
                                <div class="btn_box ">
                                    <button>
                                    {"SEND"}
                                    </button>
                                </div>
                                </form>
                            </div>
                            </div>
                        </div>
                        </div>
                    </section>

                    <section class="info_section layout_padding2">
                        <div class="container">
                        <div class="row">
                            <div class="col-md-3">
                            <div class="info_contact">
                                <h4>
                                {"Address"}
                                </h4>
                                <div class="contact_link_box">
                                <a href="">
                                    <i class="fa fa-map-marker" aria-hidden="true"></i>
                                    <span>
                                    {"Location"}
                                    </span>
                                </a>
                                <a href="">
                                    <i class="fa fa-phone" aria-hidden="true"></i>
                                    <span>
                                    {"Call +01 1234567890"}
                                    </span>
                                </a>
                                <a href="">
                                    <i class="fa fa-envelope" aria-hidden="true"></i>
                                    <span>
                                    {"demo@gmail.com"}
                                    </span>
                                </a>
                                </div>
                            </div>
                            <div class="info_social">
                                <a href="">
                                <i class="fa fa-facebook" aria-hidden="true"></i>
                                </a>
                                <a href="">
                                <i class="fa fa-twitter" aria-hidden="true"></i>
                                </a>
                                <a href="">
                                <i class="fa fa-linkedin" aria-hidden="true"></i>
                                </a>
                                <a href="">
                                <i class="fa fa-instagram" aria-hidden="true"></i>
                                </a>
                            </div>
                            </div>
                            <div class="col-md-3">
                            <div class="info_link_box">
                                <h4>
                                {"Links"}
                                </h4>
                                <div class="info_links">
                                <a class="active" href="index.html">
                                    <img src="/images/crypto.png" alt=""/>
                                    {"Home"}
                                </a>
                                <a class="" href="about.html">
                                    <img src="/images/crypto.png" alt=""/>
                                    {"About"}
                                </a>
                                <a class="" href="service.html">
                                    <img src="/images/crypto.png" alt=""/>
                                    {"Services"}
                                </a>
                                <a class="" href="price.html">
                                    <img src="/images/crypto.png" alt=""/>
                                    {"Pricing"}
                                </a>
                                <a class="" href="contact.html">
                                    <img src="/images/crypto.png" alt=""/>
                                    {"Contact Us"}
                                </a>
                                </div>
                            </div>
                            </div>
                            <div class="col-md-3">
                            <div class="info_detail">
                                <h4>
                                {"Info"}
                                </h4>
                                <p>
                                {"necessary, making this the first true generator on the Internet. It uses a dictionary of over 200 Latin words, combined with a handful"}
                                </p>
                            </div>
                            </div>
                            <div class="col-md-3 mb-0">
                            <h4>
                                {"Subscribe"}
                            </h4>
                            <form action="#">
                                <input type="text" placeholder="Enter email" />
                                <button type="submit">
                                {"Subscribe"}
                                </button>
                            </form>
                            </div>
                        </div>
                        </div>
                    </section>

                    <footer class="footer_section">
                        <div class="container">
                        <p>
                            <span id="displayYear"></span> {"All Rights Reserved By"}
                            <a href="https://html.design/">{"Free Html Templates"}</a>
                        </p>
                        </div>
                    </footer>
                </main>
            </body>
        </>
    }
}
