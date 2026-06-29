#[derive(Debug, Clone)]
pub struct Model {
    weights: Vec<f32>,
    pub bias: f32,
    pub learning_rate: f32,
    pub l2: f32,
}

impl Model {
    pub fn new(n_features: usize, learning_rate: f32, l2: f32) -> Self {
        Self {
            weights: vec![0.0; n_features],
            bias: 0.0,
            learning_rate,
            l2,
        }
    }

    pub fn n_features(&self) -> usize {
        self.weights.len()
    }

    pub fn predict(&self, features: &[usize]) -> f32 {
        let mut z = self.bias;
        for &idx in features {
            if let Some(weight) = self.weights.get(idx) {
                z += weight;
            }
        }
        sigmoid(z)
    }

    pub fn train_one(&mut self, features: &[usize], label: f32, sample_weight: f32) {
        let prediction = self.predict(features);
        let error = (label - prediction) * sample_weight;
        for &idx in features {
            if let Some(weight) = self.weights.get_mut(idx) {
                *weight *= 1.0 - self.learning_rate * self.l2;
                *weight += self.learning_rate * error;
            }
        }
        self.bias += self.learning_rate * error;
    }

    pub fn to_blob(&self) -> Vec<u8> {
        let mut blob = Vec::with_capacity(16 + self.weights.len() * 4);
        blob.extend_from_slice(b"VLM1");
        blob.extend_from_slice(&1u32.to_le_bytes());
        blob.extend_from_slice(&(self.weights.len() as u32).to_le_bytes());
        blob.extend_from_slice(&self.bias.to_le_bytes());
        for weight in &self.weights {
            blob.extend_from_slice(&weight.to_le_bytes());
        }
        blob
    }

    pub fn from_blob(blob: &[u8], learning_rate: f32, l2: f32) -> anyhow::Result<Self> {
        anyhow::ensure!(blob.len() >= 16, "model blob too short");
        anyhow::ensure!(&blob[0..4] == b"VLM1", "invalid model blob magic");
        let version = u32::from_le_bytes(blob[4..8].try_into()?);
        anyhow::ensure!(version == 1, "unsupported model version {version}");
        let n_features = u32::from_le_bytes(blob[8..12].try_into()?) as usize;
        let bias = f32::from_le_bytes(blob[12..16].try_into()?);
        anyhow::ensure!(
            blob.len() == 16 + n_features * 4,
            "model blob length mismatch"
        );
        let mut weights = Vec::with_capacity(n_features);
        for chunk in blob[16..].chunks_exact(4) {
            weights.push(f32::from_le_bytes(chunk.try_into()?));
        }
        Ok(Self {
            weights,
            bias,
            learning_rate,
            l2,
        })
    }
}

pub fn sigmoid(x: f32) -> f32 {
    if x >= 0.0 {
        1.0 / (1.0 + (-x).exp())
    } else {
        let e = x.exp();
        e / (1.0 + e)
    }
}
