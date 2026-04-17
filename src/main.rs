use reqwest::Client;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::io;

// ---------------- ПАМЯТЬ ----------------
fn load_memory() -> HashMap<String, String> {
    let data = fs::read_to_string("memory.json").unwrap_or("{}".to_string());
    serde_json::from_str(&data).unwrap_or(HashMap::new())
}

fn save_memory(memory: &HashMap<String, String>) {
    let json = serde_json::to_string_pretty(memory).unwrap();
    fs::write("memory.json", json).unwrap();
}

// ---------------- ПОЛУЧЕНИЕ ACCESS TOKEN ----------------
async fn get_token(client: &Client, client_id: &str, client_secret: &str) -> Result<String, String> {
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine;
    use uuid::Uuid;

    let creds = format!("{}:{}", client_id, client_secret);
    let base64_creds = STANDARD.encode(creds);

    let rq_uid = Uuid::new_v4().to_string();

    let response = client
        .post("https://ngw.devices.sberbank.ru:9443/api/v2/oauth")
        .header("Authorization", format!("Basic {}", base64_creds))
        .header("RqUID", rq_uid)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .header("Accept", "application/json")
        .body("scope=GIGACHAT_API_PERS")
        .send()
        .await
        .map_err(|e| format!("Ошибка запроса токена: {}", e))?;

    // 👇 ВАЖНО: сначала получаем текст
    let text = response.text().await
        .map_err(|e| format!("Ошибка чтения ответа: {}", e))?;

    println!("\nОТВЕТ СЕРВЕРА:\n{}\n", text);

    // 👇 потом пробуем распарсить JSON
    let json: Value = serde_json::from_str(&text)
        .map_err(|e| format!("Ошибка JSON: {}", e))?;

    if let Some(token) = json["access_token"].as_str() {
        Ok(token.to_string())
    } else {
        Err(format!("Токен не найден: {:?}", json))
    }
}

// ---------------- MAIN ----------------
#[tokio::main]
async fn main() {
    // Вставь сюда свои ClientID и ClientSecret из GigaChat
    let client_id = "019c95a8-db0d-799b-aec6-10d7ab233108";
    let client_secret = "d3842d2d-c9ee-4d70-8704-09baaca7b17c";

    let client = Client::new();

    println!("Получаю токен...");
    let token = match get_token(&client, client_id, client_secret).await {
        Ok(t) => t,
        Err(e) => {
            println!("{}", e);
            return;
        }
    };

    println!("Джарвис готов.");

    let mut memory = load_memory();
    let mut messages: Vec<Value> = Vec::new();

    loop {
        let mut question = String::new();
        io::stdin().read_line(&mut question).expect("Ошибка ввода");
        let question = question.trim();

        if question.to_lowercase() == "выход" {
            break;
        }

        // ---------------- обработка имени ----------------
        if question.to_lowercase().starts_with("меня зовут") {
            let name = question["меня зовут".len()..].trim().to_string();
            memory.insert("name".to_string(), name.clone());
            save_memory(&memory);
            println!("Джарвис:\nПриятно познакомиться, {}.\n", name);
            continue;
        }

        // Добавляем пользовательский ввод в историю
        messages.push(json!({
            "role": "user",
            "content": question
        }));

        // ---------------- формируем messages для запроса ----------------
        let system_message = if let Some(name) = memory.get("name") {
            format!("Ты Джарвис — интеллектуальный ассистент. Пользователя зовут {}. Говори спокойно, кратко и вежливо.", name)
        } else {
            "Ты Джарвис — интеллектуальный ассистент. Говори спокойно, кратко и вежливо.".to_string()
        };

        let mut messages_for_request = vec![
            json!({
                "role": "system",
                "content": system_message
            })
        ];

        for msg in &messages {
            messages_for_request.push(msg.clone());
        }

        // ---------------- запрос к GigaChat ----------------
        let response = client
            .post("https://gigachat.devices.sberbank.ru/api/v1/chat/completions")
            .header("Authorization", format!("Bearer {}", token))
            .json(&json!({
                "model": "GigaChat",
                "messages": messages_for_request,
                "temperature": 0.5
            }))
            .send()
            .await;

        let body: Value = match response {
            Ok(r) => match r.json().await {
                Ok(j) => j,
                Err(e) => {
                    println!("Ошибка разбора ответа сервера: {}", e);
                    continue;
                }
            },
            Err(e) => {
                println!("Ошибка запроса к серверу: {}", e);
                continue;
            }
        };

        if let Some(answer) = body["choices"][0]["message"]["content"].as_str() {
            println!("\nДжарвис:\n{}\n", answer);
            messages.push(json!({
                "role": "assistant",
                "content": answer
            }));
        if messages.len() > 10 {
            messages.drain(0..2);
        }
        } else {
            println!("Ошибка ответа: {:?}", body);
        }
    }
}