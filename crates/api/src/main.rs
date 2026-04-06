use hft_api::run;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    run().await.map_err(|e| e as Box<dyn std::error::Error>)
}
